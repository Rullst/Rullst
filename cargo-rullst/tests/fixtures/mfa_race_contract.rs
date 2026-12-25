//! The generated second sign-in step (`make:mfa`) under parallel requests on
//! the application's own database server: `.github/check-auth-starter-sql.py`
//! runs it in a generated project against PostgreSQL, MySQL and MariaDB,
//! where statements of parallel transactions interleave, and
//! `tests/oauth_scaffold_cli.rs` against a SQLite file (one writer at a
//! time). However many sign-ins and codes arrive together, five codes are
//! checked in five minutes, at most two of them from sessions, so sessions
//! cannot keep the owner from signing in, and a valid one signs in once.
use rullst::async_runtime::tokio::task::JoinHandle;
use rullst::db::{Orm, sqlx};
use rullst::server::{Body, Extension, IntoResponse, Request, Response, StatusCode};
use rullst::web::axum::{Router, routing::post};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const EMAIL: &str = "race@example.test";
/// What `make:mfa` promises for each account in five minutes.
const MAX_CODES: usize = 5;
/// How many of those the form that turns the factor off may take.
const MAX_STEP_UPS: usize = 2;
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
    assert_eq!(attempts().await, [(1,), (1,)]);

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

/// A sign-in never moves the expiry of a live challenge back. One that waited
/// for the row has read the clock before the row's own sign-in did; here the
/// row is 100 seconds ahead of it instead.
async fn a_late_sign_in_keeps_the_later_expiry(app: &Router) {
    execute("DELETE FROM mfa_challenges").await;
    let expiry = async || {
        let (expires_at,): (i64,) = sqlx::query_as("SELECT expires_at FROM mfa_challenges")
            .fetch_one(Orm::pool().unwrap())
            .await
            .unwrap();
        expires_at
    };
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    assert!(cookie(&signed_in, "rullst_mfa_challenge").is_some());
    execute("UPDATE mfa_challenges SET expires_at = expires_at + 100").await;
    let later = expiry().await;
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    assert!(cookie(&signed_in, "rullst_mfa_challenge").is_some());
    assert_eq!(expiry().await, later, "the sign-in moved the expiry back");
}

/// A code whose challenge a newer sign-in replaces before it is counted: the
/// page asks to sign in again, it does not say that the codes are used up.
async fn a_replaced_challenge_is_no_lockout(app: &Router) {
    execute("DELETE FROM mfa_challenges").await;
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    let challenge = cookie(&signed_in, "rullst_mfa_challenge").unwrap();
    // The newer sign-in holds the row: the code finds its challenge, then
    // waits to be counted.
    let mut newer = Orm::pool().unwrap().begin().await.unwrap();
    sqlx::query("UPDATE mfa_challenges SET id_hash = 'newer'")
        .execute(&mut *newer)
        .await
        .unwrap();
    let app = app.clone();
    let waiting = rullst::runtime::spawn(async move {
        request(&app, "/login/mfa", Some(&challenge), "code=000000".to_owned()).await.status()
    });
    rullst::runtime::time::sleep(std::time::Duration::from_millis(300)).await;
    newer.commit().await.unwrap();
    assert_eq!(waiting.await.unwrap(), StatusCode::BAD_REQUEST);
}

/// Removing the factor also removes the codes counted against it.
async fn a_removed_factor_takes_its_codes_along(app: &Router, user: i32, key: &str) {
    execute("DELETE FROM mfa_challenges").await;
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    assert!(cookie(&signed_in, "rullst_mfa_challenge").is_some());
    execute("UPDATE mfa_challenges SET attempts = 5").await;
    super::remove_factor(user).await.unwrap();
    assert_eq!(super::is_enrolled(user).await, Ok(false));
    assert_eq!(attempts().await, []);
    execute(&format!(
        "INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({user}, '{key}', 1)"
    ))
    .await;
}

async fn attempts() -> Vec<(i32,)> {
    sqlx::query_as("SELECT attempts FROM mfa_challenges")
        .fetch_all(Orm::pool().unwrap())
        .await
        .unwrap()
}

/// A valid step-up code gives its attempt back to the challenge that counted
/// it, not to one that started while the code was checked. Not on SQLite,
/// where the transaction that holds the code would also stop its count.
async fn a_refund_leaves_a_newer_challenge_alone(app: &Router, user: i32, code: String) {
    execute("DELETE FROM mfa_challenges").await;
    execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
    let mut factor = Orm::pool().unwrap().begin().await.unwrap();
    sqlx::query("UPDATE user_mfa_factors SET last_accepted_step = 1")
        .execute(&mut *factor)
        .await
        .unwrap();
    let step_up = rullst::runtime::spawn(async move { super::verify_step_up(user, &code).await });
    for _ in 0..100 {
        if attempts().await == [(1,)] {
            break;
        }
        rullst::runtime::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(attempts().await, [(1,)], "the step-up code was not counted");
    // That challenge ends, and the next one counts a wrong code.
    execute("DELETE FROM mfa_challenges").await;
    rullst::runtime::time::sleep(std::time::Duration::from_millis(1_100)).await;
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    let challenge = cookie(&signed_in, "rullst_mfa_challenge").unwrap();
    request(app, "/login/mfa", Some(&challenge), "code=none".to_owned()).await;
    assert_eq!(attempts().await, [(1,)]);
    factor.commit().await.unwrap();
    assert_eq!(step_up.await.unwrap(), Ok(()));
    assert_eq!(attempts().await, [(1,)], "the refund went to a newer challenge");
}

/// The answers of one flood, by what they say about the code.
#[derive(Default)]
struct Answers {
    wrong: usize,
    /// Those of `wrong` that came from a session.
    step_ups: usize,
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

    /// Waits for `clients` and adds their answers.
    async fn add(&mut self, clients: Vec<JoinHandle<Self>>) {
        for client in clients {
            let answers = client.await.unwrap();
            self.wrong += answers.wrong;
            self.step_ups += answers.step_ups;
            self.unavailable += answers.unavailable;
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
                let before = answers.wrong;
                answers.count(answer.status());
                if disable && client % 4 == 1 {
                    answers.step_ups += answers.wrong - before;
                }
            }
            answers
        })
    });
    let mut total = Answers::default();
    total.add(clients.collect()).await;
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

/// Every client sends wrong codes from a session of the account, while (or,
/// with `first`, before) the owner signs in: with the password, two wrong
/// codes and the right one. The answers to the sessions, or what kept the
/// owner out.
async fn owner_signs_in(
    app: &Router,
    wrong: &str,
    code: impl Fn() -> String,
    first: bool,
) -> Result<Answers, String> {
    let form = format!("code={wrong}");
    let mut clients = (0..CLIENTS)
        .map(|_| {
            let (app, form) = (app.clone(), form.clone());
            rullst::runtime::spawn(async move {
                let mut answers = Answers::default();
                for _ in 0..ROUNDS {
                    answers.count(request(&app, "/disable", None, form.clone()).await.status());
                }
                answers
            })
        })
        .collect::<Vec<_>>();
    let mut total = Answers::default();
    if first {
        total.add(std::mem::take(&mut clients)).await;
    }
    let signed_in = request(app, "/first-factor", None, String::new()).await;
    let challenge = cookie(&signed_in, "rullst_mfa_challenge");
    let mut refused = Vec::new();
    for _ in 0..2 {
        let answer = request(app, "/login/mfa", challenge.as_deref(), form.clone()).await;
        refused.push(answer.status());
    }
    total.add(clients).await;
    let passed = request(app, "/login/mfa", challenge.as_deref(), format!("code={}", code())).await;
    if refused != [StatusCode::UNPROCESSABLE_ENTITY; 2] || cookie(&passed, "rullst_session").is_none() {
        return Err(format!(
            "the owner was kept out after {} wrong codes of sessions: sign-in {}, wrong codes {refused:?}, right code {}",
            total.wrong,
            signed_in.status(),
            passed.status()
        ));
    }
    Ok(total)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn generated_mfa_race_contract() {
    let url = rullst::config::project_setting("DATABASE_URL").unwrap().unwrap();
    Orm::init(&url).await.unwrap();
    let sqlite = Orm::driver().unwrap() == "sqlite";
    if sqlite {
        for migration in crate::migrations::get_migrations() {
            migration.up().await.unwrap();
        }
    }
    execute(&format!("INSERT INTO users (name, email) VALUES ('Race', '{EMAIL}')")).await;
    let user = crate::models::user::User::find_by_email(EMAIL).await.unwrap().unwrap().id;
    let key = rullst::security::runtime::generate_mfa_secret();
    execute(&format!(
        "INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({user}, '{key}', 1)"
    ))
    .await;
    if !sqlite {
        deadlock_is_retried_once().await;
    }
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

    a_late_sign_in_keeps_the_later_expiry(&app).await;
    a_replaced_challenge_is_no_lockout(&app).await;
    a_removed_factor_takes_its_codes_along(&app, user, &key).await;
    if !sqlite {
        a_refund_leaves_a_newer_challenge_alone(&app, user, code()).await;
    }

    let mut failures = Vec::new();
    for (name, disable) in [("sign-in", false), ("sign-in and disable", true)] {
        let mut checked = Vec::new();
        let mut step_ups = Vec::new();
        let mut unavailable = 0;
        for _ in 0..WINDOWS {
            execute("DELETE FROM mfa_challenges").await;
            let answers = flood(&app, wrong, disable).await;
            checked.push(answers.wrong);
            step_ups.push(answers.step_ups);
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
        step_ups.sort_unstable();
        println!("{name}: wrong codes answered 422 in each window {checked:?}, of which from sessions {step_ups:?}, {unavailable} requests answered 503");
        if step_ups.iter().any(|&step_ups| step_ups > MAX_STEP_UPS) {
            failures.push(format!("{name}: more than two codes of sessions in a window: {step_ups:?}"));
        }
        // The fifth wrong code of a sign-in answers 429 unless a parallel one
        // was counted meanwhile, so four or five answer 422.
        if checked.iter().any(|checked| !(MAX_CODES - 1..=MAX_CODES).contains(checked)) {
            failures.push(format!("{name}: not five codes in a window: {checked:?}"));
        }
    }

    // Codes from sessions never keep the owner from signing in.
    let mut step_ups = Vec::new();
    let mut unavailable = 0;
    for window in 0..WINDOWS {
        execute("DELETE FROM mfa_challenges").await;
        execute("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
        match owner_signs_in(&app, wrong, code, window % 2 == 0).await {
            Ok(answers) => {
                step_ups.push(answers.wrong);
                unavailable += answers.unavailable;
                if answers.wrong > MAX_STEP_UPS {
                    failures.push(format!("{} codes of sessions in a window", answers.wrong));
                }
            }
            Err(failure) => failures.push(failure),
        }
    }
    println!("owner's sign-in: codes of sessions answered 422 in each window {step_ups:?}, {unavailable} requests answered 503");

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
