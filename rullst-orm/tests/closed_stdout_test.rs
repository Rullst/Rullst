//! Migrations and queries whose lines cannot be written, as when the program
//! that read them has exited, still run and are recorded, and the lines are
//! what `println!` wrote. `println!` would panic there.
#![cfg(all(unix, not(any(feature = "strict-postgres", feature = "strict-mysql"))))]

use rullst_orm::schema::migration::{Migration, run_artisan_with_args};
use rullst_orm::schema::{Schema, enable_query_log};
use rullst_orm::{Error, Orm, async_trait};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const DIRECTORY: &str = "RULLST_TEST_CLOSED_STDOUT_DIRECTORY";
const CLOSED: &str = "RULLST_TEST_CLOSED_STDOUT";

#[derive(rullst_orm::Orm, Debug, Clone)]
#[orm(table = "closed_stdout_notes", full_row_save)]
struct Note {
    id: i32,
    title: String,
}

/// One migration in a transaction and one without.
struct Create {
    table: &'static str,
    within_transaction: bool,
}

#[async_trait]
impl Migration for Create {
    fn name(&self) -> &'static str {
        self.table
    }

    fn within_transaction(&self) -> bool {
        self.within_transaction
    }

    async fn up(&self) -> Result<(), Error> {
        Schema::create(self.table, |table| {
            table.id();
            table.string("title").not_null();
        })
        .await
    }

    async fn down(&self) -> Result<(), Error> {
        Schema::drop_if_exists(self.table).await
    }
}

async fn artisan(command: &str) {
    let migrations: Vec<Box<dyn Migration>> = vec![
        Box::new(Create {
            table: "closed_stdout_notes",
            within_transaction: false,
        }),
        Box::new(Create {
            table: "closed_stdout_tags",
            within_transaction: true,
        }),
    ];
    let arguments = ["app".to_string(), command.to_string()];
    let done = run_artisan_with_args(&arguments, migrations, Vec::new()).await;
    done.unwrap();
}

async fn recorded_migrations() -> i64 {
    let query = Orm::raw("SELECT COUNT(*) FROM migrations");
    query.map_to::<(i64,)>().await.unwrap()[0].0
}

async fn run() {
    Orm::init("sqlite:app.db?mode=rwc").await.unwrap();
    artisan("migrate").await;
    assert_eq!(recorded_migrations().await, 2);
    artisan("status").await;
    enable_query_log();
    let insert = Orm::raw("INSERT INTO closed_stdout_notes (title) VALUES (?)").bind("first");
    assert_eq!(insert.execute().await.unwrap(), 1);
    let mut note = Note {
        id: 0,
        title: "second".to_string(),
    };
    note.save().await.unwrap();
    note.title = "third".to_string();
    note.save().await.unwrap();
    let found = Note::query().where_eq("title", "third").get().await;
    assert_eq!(found.unwrap().len(), 1);
    assert_eq!(Note::query().count().await.unwrap(), 2);
    note.delete().await.unwrap();
    rullst_orm::schema::disable_query_log();
    artisan("migrate:rollback").await;
    assert_eq!(recorded_migrations().await, 0);
}

/// The process of the tests below; does nothing in a normal run.
#[test]
fn orm_process() {
    if std::env::var_os(DIRECTORY).is_none() {
        return;
    }
    // The parent closes our stdout before it closes our stdin.
    std::io::stdin().lines().for_each(drop);
    if std::env::var_os(CLOSED).is_some() {
        assert!(writeln!(std::io::stdout(), "probe").is_err());
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(run());
    std::fs::write("done", "").unwrap();
    // The harness could not print a passed test.
    std::process::exit(0);
}

/// Runs [`orm_process`] in `directory` and returns what it printed.
fn output_of_process(directory: &Path, closed: bool) -> String {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["orm_process", "--exact", "--nocapture", "--test-threads=1"])
        .current_dir(directory)
        .env(DIRECTORY, directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if closed {
        command.env(CLOSED, "1");
    }
    let mut child = command.spawn().unwrap();
    // The test harness prints before the test starts and would stop on a
    // closed stdout, so close it after that.
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("running 1 test") {
        line.clear();
        assert_ne!(stdout.read_line(&mut line).unwrap(), 0, "no test ran");
    }
    let mut text = String::new();
    if closed {
        // The harness writes "test orm_process ... " before it runs the test.
        std::thread::sleep(std::time::Duration::from_millis(500));
        drop(stdout);
        drop(child.stdin.take());
    } else {
        drop(child.stdin.take());
        stdout.read_to_string(&mut text).unwrap();
    }
    assert!(child.wait().unwrap().success(), "{text}");
    text
}

fn in_new_directory(name: &str, test: impl FnOnce(&Path)) {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("closed-stdout-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    test(&directory);
    assert!(directory.join("done").exists());
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
#[cfg_attr(miri, ignore)]
fn migrations_and_queries_run_when_stdout_is_closed() {
    in_new_directory("closed", |directory| {
        output_of_process(directory, true);
    });
}

#[test]
#[cfg_attr(miri, ignore)]
fn migrations_and_queries_print_their_lines() {
    in_new_directory("open", |directory| {
        let text = output_of_process(directory, false);
        let line = |name: &str, status: &str| format!("{name:<40} | {status}\n");
        let status = [
            line("Migration Name", "Status"),
            format!("{}\n", "-".repeat(55)),
            line("closed_stdout_notes", "Applied"),
            line("closed_stdout_tags", "Applied"),
        ]
        .concat();
        for expected in [
            "Migrating: closed_stdout_notes\nMigrated:  closed_stdout_notes\n\
             Migrating: closed_stdout_tags\nMigrated:  closed_stdout_tags\n",
            &status,
            "\n[SQL Debug] \"INSERT INTO closed_stdout_notes (title) VALUES (?)\" | Bindings: [1 parameter(s)]\n",
            " | Bindings: [1 parameter(s) redacted for security]\n",
            " | ID: 2\n",
            "\nRolling back: closed_stdout_tags\nRolled back:  closed_stdout_tags\n\
             Rolling back: closed_stdout_notes\nRolled back:  closed_stdout_notes\n",
        ] {
            assert!(text.contains(expected), "{expected:?} is not in {text}");
        }
    });
}
