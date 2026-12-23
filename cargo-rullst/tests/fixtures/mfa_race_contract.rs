//! The generated second sign-in step (`make:mfa`) under parallel requests on
//! the application's own database server: `.github/check-auth-starter-sql.py`
//! runs it in a generated project against PostgreSQL, MySQL and MariaDB,
//! where statements of parallel transactions interleave (SQLite has one
//! writer at a time). However many sign-ins and codes arrive together, five
//! codes are checked in five minutes and a valid one signs in once.
use rullst::db::{Orm, sqlx};
use rullst::server::{Body, Extension, IntoResponse, Request, Response, StatusCode};
use rullst::web::axum::{Router, routing::post};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const EMAIL: &str = "race@example.test";
/// What `make:mfa` promises for each account in five minutes.
const MAX_CODES: usize = 5;
/// Five-minute windows, each with its own flood of requests.
const WINDOWS: usize = 12;
const CLIENTS: usize = 12;
/// Sign-ins or codes of each client in a window.
const ROUNDS: usize = 20;

async fn request(app: &Router, uri: &str, cookie: Option<&str>, form: String) -> Response {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    let request = request.body(Body::from(form)).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

fn cookie(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok()?.split(';').next())
        .find(|pair| pair.starts_with(&format!("{name}=")) && pair.len() > name.len() + 1)
        .map(str::to_owned)
}

async fn execute(sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(Orm::pool().unwrap())
        .await
        .unwrap();
}

/// A statement that the database undoes to end a deadlock runs once more and
/// counts once; no other failure is repeated.
async fn deadlock_is_retried_once() {
    execute("DELETE FROM mfa_challenges").await;
    for account in [1, 2] {
        execute(&format!(
            "INSERT INTO mfa_challenges (user_id, id_hash, target, session_epoch, attempts, expires_at) VALUES ({account}, 'deadlock{account}', '/', 0, 0, 0)"
        ))
        .await;
    }
    // The other transaction holds row 2 (with more changes, so that InnoDB
    // undoes the statement), then asks for row 1, which the statement holds
    // while it waits for row 2.
    let mut other = Orm::pool().unwrap().begin().await.unwrap();
    for change in 0..20 {
        let sql = format!("UPDATE mfa_challenges SET target = '/{change}' WHERE user_id = 2");
        sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&mut *other).await.unwrap();
    }
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = runs.clone();
    let statement = rullst::runtime::spawn(async move {
        super::factor::retried(|| {
            counted.fetch_add(1, Ordering::Relaxed);
            sqlx::query("UPDATE mfa_challenges SET attempts = attempts + 1 WHERE user_id IN (1, 2)")
                .execute(Orm::pool().unwrap())
        })
        .await
        .unwrap()
        .rows_affected()
    });
    rullst::runtime::time::sleep(std::time::Duration::from_millis(300)).await;
    sqlx::query("UPDATE mfa_challenges SET target = '/other' WHERE user_id = 1")
        .execute(&mut *other)
        .await
        .unwrap();
    other.commit().await.unwrap();
    assert_eq!(statement.await.unwrap(), 2);
    assert_eq!(runs.load(Ordering::Relaxed), 2, "no deadlock was reported");
    let attempts: Vec<(i32,)> = sqlx::query_as("SELECT attempts FROM mfa_challenges")
        .fetch_all(Orm::pool().unwrap())
        .await
        .unwrap();
    assert_eq!(attempts, [(1,), (1,)]);

    let runs = AtomicUsize::new(0);
    let duplicate = super::factor::retried(|| {
        runs.fetch_add(1, Ordering::Relaxed);
        sqlx::query("INSERT INTO mfa_challenges (user_id, id_hash, target, session_epoch, attempts, expires_at) VALUES (1, 'again', '/', 0, 0, 0)")
            .execute(Orm::pool().unwrap())
    })
    .await;
    assert!(duplicate.is_err());
    let lost = super::factor::retried(|| {
        runs.fetch_add(1, Ordering::Relaxed);
        async { Err::<(), _>(sqlx::Error::PoolTimedOut) }
    })
    .await;
    assert!(lost.is_err());
    assert_eq!(runs.load(Ordering::Relaxed), 2);
    execute("DELETE FROM mfa_challenges").await;
}

/// The answers of one flood, by what they say about the code.
#[derive(Default)]
struct Answers {
    wrong: usize,
    unavailable: usize,
}

impl Answers {
    fn count(&mut self, status: StatusCode) {
        match status {
            // The code was checked, and more may follow.
            StatusCode::UNPROCESSABLE_ENTITY => self.wrong += 1,
            StatusCode::SERVICE_UNAVAILABLE => self.unavailable += 1,
            _ => {}
        }
    }
}

/// Half of the clients keep signing in while the others send one wrong code
/// for each new challenge they see; with `disable`, half of those send it to
/// turn the factor off. Then one client goes on alone until the window is
/// used up.
async fn flood(app: &Router, wrong: &str, disable: bool) -> Answers {
    let newest = Arc::new(Mutex::new(None::<String>));
    let form = format!("code={wrong}");
    let clients = (0..CLIENTS).map(|client| {
        let (app, form, newest) = (app.clone(), form.clone(), newest.clone());
        rullst::runtime::spawn(async move {
            let mut answers = Answers::default();
            let mut used = None;
            for _ in 0..ROUNDS {
                if client % 2 == 0 {
                    let signed_in = request(&app, "/first-factor", None, String::new()).await;
                    if let Some(challenge) = cookie(&signed_in, "rullst_mfa_challenge") {
                        *newest.lock().unwrap() = Some(challenge);
                    }
                    continue;
                }
                let mut challenge = None;
                for _ in 0..200 {
                    challenge = newest.lock().unwrap().clone();
                    if challenge != used {
                        break;
                    }
                    rullst::runtime::time::sleep(std::time::Duration::from_micros(100)).await;
                }
                if challenge == used {
                    break;
                }
                used = challenge.clone();
                let answer = if disable && client % 4 == 1 {
                    request(&app, "/disable", None, form.clone()).await
                } else {
                    request(&app, "/login/mfa", challenge.as_deref(), form.clone()).await
                };
                answers.count(answer.status());
            }
            answers
        })
    });
    let mut total = Answers::default();
    for client in clients.collect::<Vec<_>>() {
        let answers = client.await.unwrap();
        total.wrong += answers.wrong;
        total.unavailable += answers.unavailable;
    }
    for _ in 0..=MAX_CODES {
        let signed_in = request(app, "/first-factor", None, String::new()).await;
        let Some(challenge) = cookie(&signed_in, "rullst_mfa_challenge") else {
            break;
        };
        let answer = request(app, "/login/mfa", Some(&challenge), form.clone()).await;
        total.count(answer.status());
    }
    total
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn generated_mfa_race_contract() {
    let url = rullst::config::project_setting("DATABASE_URL").unwrap().unwrap();
    Orm::init(&url).await.unwrap();
    execute(&format!("INSERT INTO users (name, email) VALUES ('Race', '{EMAIL}')")).await;
    let user = crate::models::user::User::find_by_email(EMAIL).await.unwrap().unwrap().id;
    let key = rullst::security::runtime::generate_mfa_secret();
    execute(&format!(
        "INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({user}, '{key}', 1)"
    ))
    .await;
    deadlock_is_retried_once().await;
    let code = || rullst::security::runtime::generate_totp_code(&key).unwrap();
    let wrong = if code() == "000000" { "111111" } else { "000000" };
    // The real handlers; `/first-factor` stands for the password check, after
    // which `login_submit` calls the same hook.
    let app = Router::new()
        .route(
            "/first-factor",
            post(move || async move {
                match super::second_step_at(user, 0, "/dashboard").await {
                    Ok(response) => response.unwrap(),
                    Err(error) => super::status_of(error).into_response(),
                }
            }),
        )
        .route("/login/mfa", post(super::challenge_submit))
        .route("/disable", post(super::disable).layer(Extension(user)));

    let mut failures = Vec::new();
    for (name, disable) in [("sign-in", false), ("sign-in and disable", true)] {
        let mut checked = Vec::new();
        let mut unavailable = 0;
        for _ in 0..WINDOWS {
            execute("DELETE FROM mfa_challenges").await;
            let answers = flood(&app, wrong, disable).await;
            checked.push(answers.wrong);
            unavailable += answers.unavailable;
            // The window is used up: a valid code is refused everywhere.
            let next = request(&app, "/first-factor", None, String::new()).await;
            if next.status() != StatusCode::TOO_MANY_REQUESTS {
                failures.push(format!("{name}: a new sign-in after the flood answered {}", next.status()));
            }
            let off = request(&app, "/disable", None, format!("code={}", code())).await;
            if off.status() != StatusCode::TOO_MANY_REQUESTS {
                failures.push(format!("{name}: disable after the flood answered {}", off.status()));
                execute(&format!("DELETE FROM user_mfa_factors WHERE user_id = {user}")).await;
                execute(&format!(
                    "INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({user}, '{key}', 1)"
                ))
                .await;
            }
        }
        checked.sort_unstable();
        println!("{name}: wrong codes answered 422 in each window {checked:?}, {unavailable} requests answered 503");
        // The fifth wrong code of a sign-in answers 429 unless a parallel one
        // was counted meanwhile, so four or five answer 422.
        if checked.iter().any(|checked| !(MAX_CODES - 1..=MAX_CODES).contains(checked)) {
            failures.push(format!("{name}: not five codes in a window: {checked:?}"));
        }
    }

    // One valid code from many tabs of one sign-in: one session.
    for _ in 0..WINDOWS {
        execute("DELETE FROM mfa_challenges").await;
        execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
        let signed_in = request(&app, "/first-factor", None, String::new()).await;
        let challenge = cookie(&signed_in, "rullst_mfa_challenge").unwrap();
        let valid = code();
        let tabs = (0..4).map(|_| {
            let (app, challenge, valid) = (app.clone(), challenge.clone(), valid.clone());
            rullst::runtime::spawn(async move {
                let answer =
                    request(&app, "/login/mfa", Some(&challenge), format!("code={valid}")).await;
                cookie(&answer, "rullst_session").is_some()
            })
        });
        let mut sessions = 0;
        for tab in tabs.collect::<Vec<_>>() {
            sessions += usize::from(tab.await.unwrap());
        }
        if sessions != 1 {
            failures.push(format!("one code issued {sessions} sessions"));
        }
    }

    // Parallel reset requests of one account: one token in each cooldown.
    let mut now = crate::models::password_reset::unix_now();
    let mut issued = Vec::new();
    for _ in 0..WINDOWS {
        now += 3_600;
        let requests = (0..CLIENTS)
            .map(|_| rullst::runtime::spawn(crate::models::password_reset::issue(user, now)));
        let mut tokens = 0;
        for request in requests.collect::<Vec<_>>() {
            tokens += usize::from(matches!(request.await.unwrap(), Ok(Some(_))));
        }
        issued.push(tokens);
    }
    println!("reset tokens issued in each cooldown {issued:?}");
    if issued.iter().any(|&issued| issued != 1) {
        failures.push(format!("reset tokens issued in each cooldown: {issued:?}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
