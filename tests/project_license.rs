use std::path::Path;

#[test]
fn repository_license_manifest_readme_and_about_agree_on_mitnc() {
    let license = include_str!("../LICENSE");
    let manifest = include_str!("../Cargo.toml");
    let readme = include_str!("../README.md");
    assert!(license.starts_with("MIT + NO CLAUDE License (MITNC-1.0)"));
    assert!(license.contains("SPDX-License-Identifier: LicenseRef-MITNC-1.0"));
    assert!(license.contains("Copyright (c) 2026 Yu, BomJun"));
    assert!(license.contains("2. NO CLAUDE EXCLUSION AND RESERVATION OF RIGHTS."));
    assert!(manifest.contains("license = \"LicenseRef-MITNC-1.0\""));
    assert!(readme.contains("MITNC-1.0"));
    assert!(readme.contains("](LICENSE)"));
    for messages in [
        include_str!("../src/ui/messages/en.json"),
        include_str!("../src/ui/messages/ko.json"),
    ] {
        let messages: serde_json::Value = serde_json::from_str(messages).unwrap();
        for key in ["about.meta", "about.credits_body"] {
            assert!(
                messages[key].as_str().unwrap().contains("MITNC-1.0"),
                "{key}"
            );
        }
    }
    assert!(!Path::new("tests/test_project_license.py").exists());
}
