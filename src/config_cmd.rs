//! `linkwatch config`: the effective config as TOML, with the secret values hidden unless the
//! person asks for them (release security review should 4).

/// The text that `linkwatch config` prints.
pub(crate) fn render(cfg: &lw_config::Config, show_secrets: bool) -> String {
    let shown = if show_secrets { cfg.clone() } else { cfg.redacted() };
    toml::to_string_pretty(&shown).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::render;
    use lw_config::{Config, HIDDEN};

    // Fake values planted to be found; none is a real secret.
    const PLANTED: [&str; 4] = [
        "PlantedToken-0123456789",  // gitleaks:allow
        "PlantedBearer-0123456789", // gitleaks:allow
        "https://ntfy.example.com/PlantedTopic",
        "PlantedNvdKey-0123", // gitleaks:allow
    ];

    fn with_secrets() -> Config {
        let mut cfg = Config::default();
        cfg.web.token = Some(PLANTED[0].into());
        cfg.alerts.bearer_token = Some(PLANTED[1].into());
        cfg.alerts.webhook_url = Some(PLANTED[2].into());
        cfg.router.nvd_api_key = Some(PLANTED[3].into());
        cfg
    }

    #[test]
    fn the_output_has_no_secret_value() {
        let out = render(&with_secrets(), false);
        for (i, p) in PLANTED.iter().enumerate() {
            assert!(!out.contains(p), "planted secret {i} is in the output");
        }
        assert_eq!(out.matches(&format!("\"{HIDDEN}\"")).count(), 4, "each secret is shown as hidden");
    }

    #[test]
    fn show_secrets_prints_the_values() {
        let out = render(&with_secrets(), true);
        for (i, p) in PLANTED.iter().enumerate() {
            assert!(out.contains(p), "planted secret {i} is not in the output");
        }
        assert!(!out.contains(HIDDEN));
    }

    #[test]
    fn a_config_without_secrets_prints_the_same_text() {
        let cfg = Config::default();
        assert_eq!(render(&cfg, false), render(&cfg, true));
        assert_eq!(render(&cfg, false), toml::to_string_pretty(&cfg).unwrap());
    }
}
