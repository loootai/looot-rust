//! Token from the environment. One test, its own process, so no other test sees the variables.

use looot::Looot;

#[test]
fn token_comes_from_looot_token_then_looot_api_key_and_explicit_empty_skips_env() {
    std::env::remove_var("LOOOT_TOKEN");
    std::env::remove_var("LOOOT_API_KEY");
    assert!(!Looot::new().unwrap().has_token());

    std::env::set_var("LOOOT_API_KEY", "  key-from-api-key  ");
    assert!(Looot::new().unwrap().has_token());

    std::env::set_var("LOOOT_TOKEN", "   ");
    assert!(
        Looot::new().unwrap().has_token(),
        "a blank LOOOT_TOKEN falls through to LOOOT_API_KEY"
    );

    std::env::set_var("LOOOT_TOKEN", "token-from-env");
    assert!(Looot::new().unwrap().has_token());
    assert!(
        !Looot::builder().token("").build().unwrap().has_token(),
        "an explicit empty token means no token"
    );

    std::env::set_var("LOOOT_API_URL", "http://127.0.0.1:1");
    assert_eq!(
        Looot::new().unwrap().base_url(),
        looot::DEFAULT_BASE_URL,
        "the SDK never reads LOOOT_API_URL"
    );

    std::env::remove_var("LOOOT_TOKEN");
    std::env::remove_var("LOOOT_API_KEY");
    std::env::remove_var("LOOOT_API_URL");
}
