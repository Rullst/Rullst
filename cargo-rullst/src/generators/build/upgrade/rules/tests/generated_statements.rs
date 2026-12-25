//! `V13-MFA-ATTEMPT-LIMIT`, `V13-MFA-STEP-UP-SHARE` and
//! `V13-PASSWORD-RESET-COOLDOWN`: the files that an earlier CLI wrote are
//! reported at the statement they decide from; the files this CLI writes are
//! not.

use super::super::files::{mfa_challenge_line, mfa_step_up_line, password_reset_line};
use super::files::Project;
use super::*;

const MFA: &str = "V13-MFA-ATTEMPT-LIMIT";
const STEP_UP: &str = "V13-MFA-STEP-UP-SHARE";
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

/// `count_step_up` and the statement of `replace` as the CLI of 13.1.0-rc.2
/// wrote them.
const RC2_CHALLENGE: &str = "async fn count_step_up(owner: i64) -> Result<bool, MfaError> {
    // Up to MAX_ATTEMPTS; STEP_UP_ATTEMPTS came later.
    let sql = dialect(
        \"UPDATE mfa_challenges SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ? AND expires_at > ?\",
    )?;
    query(sql).bind(owner).bind(MAX_ATTEMPTS).await
}
";

const RC2_REPLACE: &str = "async fn replace() -> Result<bool, MfaError> {
    let sql = dialect(\"UPDATE mfa_challenges SET id_hash = ?, target = ?, session_epoch = ? WHERE user_id = ? AND attempts < ? AND expires_at > ?\")?;
}
";

const RC2_REFUND: &str = "async fn verify_step_up() -> Result<(), MfaError> {
    let sql = dialect(
        \"UPDATE mfa_challenges SET attempts = attempts - 1 WHERE user_id = ? AND attempts > 0\",
    )?;
}
";

fn findings(project: &Project) -> Vec<(String, &'static str, usize)> {
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| [MFA, STEP_UP, RESET].contains(code))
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
        (&catalog::MFA_STEP_UP_SHARE, STEP_UP),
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
fn the_second_step_of_the_release_candidate_is_reported_at_its_step_up_count() {
    let project = Project::new();
    project.write(MFA_FILE, RC2_CHALLENGE);
    assert_eq!(findings(&project), [(MFA_FILE.to_string(), STEP_UP, 4)]);
    // Each step of the guide in this file is needed: the limit bound in the
    // count, not only declared, the new sign-in that writes the expiry, and
    // the attempt given back only to the challenge that counted it.
    let declared = format!(
        "{RC2_CHALLENGE}pub const STEP_UP_ATTEMPTS: i32 = 2;\nfn f() {{ other(STEP_UP_ATTEMPTS); }}\n"
    );
    assert_eq!(mfa_step_up_line(&declared), Some(4));
    let bound = declared.replace("bind(MAX_ATTEMPTS)", "bind(STEP_UP_ATTEMPTS)");
    assert_eq!(mfa_step_up_line(&bound), None);
    assert_eq!(mfa_step_up_line(&format!("{RC2_REPLACE}{bound}")), Some(2));
    let renewed = RC2_REPLACE.replace("epoch = ? WHERE", "epoch = ?, expires_at = ? WHERE");
    assert_eq!(mfa_step_up_line(&format!("{renewed}{bound}")), None);
    assert_eq!(mfa_step_up_line(&format!("{RC2_REFUND}{bound}")), Some(3));
    let tied = RC2_REFUND.replace("attempts > 0", "attempts > 0 AND expires_at <= ?");
    assert_eq!(mfa_step_up_line(&format!("{tied}{bound}")), None);
    // Wrapped over lines it is the same statement; in a doc comment, none.
    for wrap in ["\n        ", " \\\n        ", " \\\r\n        "] {
        let wrapped = RC2_CHALLENGE.replace(" WHERE user_id", &format!("{wrap}WHERE user_id"));
        assert_eq!(mfa_step_up_line(&wrapped), Some(4), "{wrap:?}");
    }
    let documented =
        "/// SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ?\n//! x\nfn a() {}\n";
    assert_eq!(mfa_step_up_line(documented), None);
    // The count of a sign-in names the challenge too: it is another one.
    let sign_in = RC2_CHALLENGE.replace("user_id = ? AND", "user_id = ? AND id_hash = ? AND");
    assert_eq!(mfa_step_up_line(&sign_in), None);
    assert_eq!(mfa_step_up_line("fn broken( {"), None);
    // An application on the release candidate gets the rule.
    let candidate = semver::Version::parse("13.1.0-rc.2").unwrap();
    assert!(catalog::MFA_STEP_UP_SHARE.introduced_after(&candidate));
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
