# Publishing looot to crates.io

Nothing is published yet. The crate name `looot` was free on crates.io on 2026-10-31.

crates.io trusted publishing only works for a crate that already exists. So the first
release goes up by hand with an API token, and every later release goes up from GitHub
Actions with no stored token.

## First release (Walid, once)

1. Sign in at https://crates.io with the GitHub account that should own the crate.
   Verify an email address under Account settings. crates.io refuses a publish without one.
2. Create an API token at https://crates.io/settings/tokens with the scope
   `publish-new` and the crate pattern `looot`. Give it a short expiry.
3. From a clean checkout of `main`:

   ```bash
   cargo login            # paste the token
   cargo test --all-features
   cargo publish --dry-run
   cargo publish
   git tag v0.1.0 && git push origin v0.1.0
   ```

   The tag push also starts `release.yml`. That run fails at the publish step because 0.1.0 is
   already on crates.io and trusted publishing is not set up yet. That failure is expected.
4. Revoke the token at https://crates.io/settings/tokens.
5. Optional: add the `loootai` GitHub org as an owner: `cargo owner --add github:loootai:<team>`.

## Turn on trusted publishing (once, after the first release)

1. On https://crates.io/crates/looot/settings, under Trusted Publishing, add a GitHub publisher:
   - Repository owner: `loootai`
   - Repository name: `looot-rust`
   - Workflow filename: `release.yml`
   - Environment: `release`
2. In GitHub, https://github.com/loootai/looot-rust/settings/environments, create the
   environment `release`. Add yourself as a required reviewer if you want to approve each publish.
3. Make sure GitHub Actions is enabled for the repo.

## Every later release

1. Bump `version` in `Cargo.toml`, run `cargo update -p looot`, and add a `CHANGELOG.md` entry.
2. Commit, push to `main`, wait for `ci` to pass.
3. `git tag v<version> && git push origin v<version>`.

`release.yml` checks that the tag matches `Cargo.toml`, runs the tests, gets a short-lived
token from crates.io over OIDC and runs `cargo publish`. docs.rs builds the docs on its own.

After the first release, change the install block in `README.md` from the git dependency to
`looot = "0.1"` and remove the "Status: not on crates.io yet" line above it.
