//! `V13-MFA-ATTEMPT-LIMIT` and `V13-PASSWORD-RESET-COOLDOWN`: the files that
//! an earlier CLI wrote are reported at the read they decide from; the files
//! this CLI writes are not.

use super::super::files::{mfa_challenge_line, password_reset_line};
use super::files::Project;
use super::*;

const MFA: &str = "V13-MFA-ATTEMPT-LIMIT";
const MFA_FILE: &str = "src/controllers/mfa/challenge.rs";
const RESET: &str = "V13-PASSWORD-RESET-COOLDOWN";
const RESET_FILE: &str = "src/models/password_reset.rs";

/// `second_step` as every CLI from 13.0.0-alpha.5 to 13.1.0-rc.1 wrote it.
const EARLIER_CHALLENGE: &str = "async fn attempts(owner: i64) -> Result<(), MfaError> {
    // The attempts of a live challenge.
    let live = dialect(\"SELECT attempts, expires_at FROM mfa_challenges WHERE user_id = ?\")?;
    Ok(())
}
";
/// `issue` as every CLI from 13.0.0-alpha.2 to 13.1.0-rc.1 wrote it.
const EARLIER_RESET: &str = "pub async fn issue(user_id: i32) -> Result<(), ResetError> {
    let latest = dialect(\"SELECT created_at FROM password_reset_tokens WHERE user_id = ?\")?;
    Ok(())
}
";

fn findings(project: &Project) -> Vec<(String, &'static str, usize)> {
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| [MFA, RESET].contains(code))
        .collect()
}

#[test]
fn files_of_an_earlier_cli_are_reported_at_the_read() {
    let project = Project::new();
    project.write(MFA_FILE, EARLIER_CHALLENGE);
    project.write(RESET_FILE, EARLIER_RESET);
    assert_eq!(
        findings(&project),
        [
            (MFA_FILE.to_string(), MFA, 3),
            (RESET_FILE.to_string(), RESET, 2)
        ]
    );
    for (rule, code) in [
        (&catalog::MFA_ATTEMPT_LIMIT, MFA),
        (&catalog::PASSWORD_RESET_COOLDOWN, RESET),
    ] {
        assert_eq!(rule.code, code);
        assert_eq!(rule.kind, FindingKind::Review);
        assert_eq!(rule.introduced, "13.1.0");
        assert!(rule.guidance.contains(&format!("reviewed {code}")));
        assert!(
            rule.guidance
                .contains("migration-v13.html#code-the-130-cli-generated")
        );
    }
    // The same text in another file is not the generated one.
    let project = Project::new();
    project.write("src/models/report.rs", EARLIER_CHALLENGE);
    assert_eq!(findings(&project), []);
}

#[test]
fn a_marker_reviews_them_and_every_package_is_read() {
    let reviewed = |source: &str, code: &str| {
        source.replace(
            "    let ",
            &format!("    // rullst-upgrade: reviewed {code}: locked by hand\n    let "),
        )
    };
    let manifest = "[package]\nname = \"app\"\n";
    let project = Project::new();
    project
        .write("Cargo.toml", manifest)
        .write(MFA_FILE, &reviewed(EARLIER_CHALLENGE, MFA))
        .write(RESET_FILE, &reviewed(EARLIER_RESET, RESET))
        .write("apps/web/Cargo.toml", manifest)
        .write(&format!("apps/web/{MFA_FILE}"), EARLIER_CHALLENGE)
        .write(&format!("apps/web/{RESET_FILE}"), EARLIER_RESET);
    let root = project.root();
    let plans = ["Cargo.toml", "apps/web/Cargo.toml"]
        .map(|path| super::files::plan(root.join(path), manifest));
    let scan = scan_workspace(root, &plans, &semver::Version::new(13, 1, 0)).unwrap();
    for (code, file) in [(MFA, MFA_FILE), (RESET, RESET_FILE)] {
        let found: Vec<_> = scan
            .findings
            .iter()
            .filter(|finding| finding.rule.code == code)
            .map(|finding| finding.path.strip_prefix(root).unwrap().to_owned())
            .collect();
        assert_eq!(found, [Path::new("apps/web").join(file)]);
        assert!(scan.reviewed.iter().any(|rule| rule.code == code));
    }
}

#[test]
fn the_files_this_cli_writes_are_not_reported() {
    let challenge = include_str!("../../../../auth/mfa/challenge.rs.template");
    let reset = include_str!("../../../../auth/password_reset_model.rs.template");
    let project = Project::new();
    project.write(MFA_FILE, challenge);
    project.write(RESET_FILE, reset);
    assert_eq!(findings(&project), []);
    // Comments are not statements.
    let note = "// SELECT attempts, expires_at FROM mfa_challenges\n// SELECT created_at FROM password_reset_tokens\n";
    assert_eq!(mfa_challenge_line(&format!("{note}{challenge}")), None);
    assert_eq!(password_reset_line(&format!("{note}{reset}")), None);
    // Nor is a file that does not tokenize.
    assert_eq!(mfa_challenge_line("fn broken( {"), None);
}
