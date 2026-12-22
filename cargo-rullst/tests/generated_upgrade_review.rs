//! Code this CLI generates already follows the review rules of
//! `cargo rullst upgrade`: a fresh starter, and a SaaS starter after every
//! `make:*` generator that writes code, plan no change with `--all-rules`.
//! Generated code a rule would flag carries a `rullst-upgrade: reviewed`
//! marker naming why it already complies.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A generated project, removed when the test ends.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new(case: &str, arguments: &[&str]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "rullst-generated-review-{case}-{}",
            rand::random::<u64>()
        ));
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        let mut command = cli(workspace);
        command
            .arg("new")
            .arg(&root)
            .args([
                "--default",
                "--docker",
                "--skip-initial-migration",
                "--vcs",
                "none",
            ])
            .args(arguments);
        let project = Self { root };
        let output = command.output().expect("run cargo rullst new");
        assert!(output.status.success(), "{case}: new\n{}", text(&output));
        project
    }

    fn run(&self, case: &str, arguments: &[&str]) {
        let output = cli(&self.root)
            .args(arguments)
            .output()
            .expect("run a generator");
        assert!(
            output.status.success(),
            "{case}: {arguments:?}\n{}",
            text(&output)
        );
    }

    /// `upgrade --dry-run --all-rules` findings as `CODE path:line`.
    fn findings(&self, case: &str) -> Vec<String> {
        let output = cli(&self.root)
            .args(["upgrade", "--dry-run", "--all-rules", "--json"])
            .output()
            .expect("run cargo rullst upgrade");
        assert!(
            output.status.success(),
            "{case}: upgrade\n{}",
            text(&output)
        );
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("stdout must contain only JSON");
        report["source_findings"]
            .as_array()
            .expect("source findings")
            .iter()
            .map(|finding| {
                format!(
                    "{} {}:{}",
                    finding["code"].as_str().unwrap_or("?"),
                    finding["path"].as_str().unwrap_or("?"),
                    finding["line"]
                )
            })
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn cli(directory: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rullst"));
    command
        .current_dir(directory)
        .env("RULLST_DISABLE_UPDATE_CHECK", "1")
        .env_remove("PORT");
    command
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn fresh_starters_have_no_upgrade_findings() {
    for (case, arguments) in [
        (
            "blank-sqlite",
            &["--blueprint", "blank", "--database", "sqlite"][..],
        ),
        (
            "blank-postgres",
            &["--blueprint", "blank", "--database", "postgres"],
        ),
        (
            "api-sqlite",
            &["--blueprint", "api", "--database", "sqlite"],
        ),
        ("api-mysql", &["--blueprint", "api", "--database", "mysql"]),
        (
            "saas-mysql",
            &["--blueprint", "saas", "--database", "mysql"],
        ),
        (
            "saas-ai",
            &["--blueprint", "saas", "--database", "sqlite", "--ai"],
        ),
    ] {
        let project = Project::new(case, arguments);
        assert_eq!(project.findings(case), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn saas_starters_after_every_code_generator_have_no_upgrade_findings() {
    for (case, database) in [("saas-sqlite", "sqlite"), ("saas-postgres", "postgres")] {
        let project = Project::new(case, &["--blueprint", "saas", "--database", database]);
        let replay_store = if database == "postgres" {
            "postgres"
        } else {
            "sqlite"
        };
        for generator in [
            &["make:oauth", "google"][..],
            &["make:oauth", "github"],
            &["make:oauth", "microsoft"],
            &["make:oauth", "apple"],
            &[
                "make:age-gate",
                "--minimum-age",
                "18",
                "--policy-version",
                "v1",
                "--tenant-ref",
                "t1",
                "--replay-store",
                replay_store,
            ],
            &[
                "make:privacy",
                "--purpose-version",
                "v1",
                "--validity-seconds",
                "86400",
                "--tenant-ref",
                "t1",
            ],
            &["make:chat"],
            &["make:chat-session"],
            &["make:mfa"],
            &["make:mail", "Welcome"],
            &["make:mail-dunning"],
            &["make:mail-invoice"],
            &["make:jwt"],
            &["make:cors"],
            &["make:pwa"],
            &["make:scalar"],
            &["make:worker", "Reports"],
            &["make:controller", "Posts"],
            &["make:model", "Post"],
            &["make:resource", "Article"],
            &["make:middleware", "Audit"],
            &["make:migration", "add_things"],
            &["make:iot", "Sensor"],
        ] {
            project.run(case, generator);
        }
        assert_eq!(project.findings(case), Vec::<String>::new(), "{case}");
    }
}
