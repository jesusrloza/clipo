# Versions and releases

clipo follows [Semantic Versioning](https://semver.org). A version is `MAJOR.MINOR.PATCH`, and its tag is the same number with
a `v` in front, such as `v0.1.1`. Commits do not change the version: it goes up once per release, however many changes it
includes.

## Which number to raise

Raise only one, the highest that applies. The numbers to its right go back to zero.

| Segment | Raise it when | Example |
|---|---|---|
| Patch | You only fixed something or improved it inside: bugs, speed, dependencies, texts | 0.1.0 → 0.1.1 |
| Minor | There is something new to use: an option, a mode, a shortcut, another language | 0.1.1 → 0.2.0 |
| Major | Updating breaks something people had: saved data or settings, commands, a supported system | 1.4.2 → 2.0.0 |

- **Before 1.0.0**, a breaking change raises the minor instead of the major. Say so in the release notes.
- **1.0.0** is a decision, not a consequence: it means that data, settings and commands are stable.
- **Documentation or CI only** needs no release.
- The numbers are not decimals: after 0.1.9 comes 0.1.10.

## When CI runs

| Event | What runs |
|---|---|
| Push to `dev` or any other branch | Nothing |
| Push to `main`, or a pull request | Linux |
| Only `docs/` or `.md` files changed | Nothing |
| Run by hand | Linux, Windows and macOS |
| `v*` tag | Linux, Windows and macOS, after checking that the tag matches `Cargo.toml`. Then it publishes the release |

A commit with `[skip ci]` in its message runs nothing, not even when you tag it. Never tag one.

Before a release, or after changing code specific to Windows or macOS, run the three systems by hand:

```bash
gh workflow run ci.yml                 # main
gh workflow run ci.yml -f system=macos-latest   # only one system
gh workflow run ci.yml --ref dev       # another branch
```

## Release a version

You need the [GitHub CLI](https://cli.github.com) and, once, `cargo install cargo-edit`.

1. On an up-to-date `main`, raise the version. This updates `Cargo.toml` and `Cargo.lock`:

   ```bash
   cargo set-version --bump patch     # or minor, or major
   ```

2. Commit and push it, with the new number:

   ```bash
   git commit -am "clipo 0.1.1"
   git push
   ```

3. Test the three systems and wait for them to pass:

   ```bash
   gh workflow run ci.yml
   gh run list --workflow ci.yml --event workflow_dispatch --limit 1
   gh run watch
   ```

4. Tag that commit and push the tag:

   ```bash
   git tag -a v0.1.1 -m "clipo 0.1.1"
   git push origin v0.1.1
   ```

5. When the tag passes too, CI publishes the release by itself, with the downloads for each system and notes taken from
   the commits. Improve the notes if they need it:

   ```bash
   gh release edit v0.1.1 --notes-file notes.md
   ```

`package.sh` makes the downloads. Running CI by hand makes them too, without publishing: they stay with that run for 3 days.

If a job was never picked up ("not acquired by Runner"), GitHub had no free machine, which happens with macOS. Repeat only
that part with `gh run rerun --failed`.

If step 3 fails for any other reason, fix it on `main` and repeat it: there is no tag yet, so the number is still free. Once a tag is pushed, do
not move it or reuse it. Fix the problem and release the next patch.
