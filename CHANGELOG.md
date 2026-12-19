# Changelog

All notable changes to **TermAI** are recorded here in clear, non-technical language suitable for release notes.

This project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Release tags use a `v` prefix (for example `v1.0.0`). Release sections use the same four buckets throughout: **Major Feature**, **Minor Feature**, **Bug Fixes**, and **Miscellaneous**.

> **How releases work:** The newest numbered heading below is the current version, and it must
> match the version in `Cargo.toml`. Every commit that reaches `main` is built and published as
> that version, tagged `vX.Y.Z`, with that section as the release notes. If the version is already
> released, its tag, files and notes are replaced with the new build. Entries under `[Unreleased]`
> never appear in release notes.

## [Unreleased]

> **Contributors:** Put every user-facing change here under the matching bucket (**Major
> Feature**, **Minor Feature**, **Bug Fixes**, or **Miscellaneous**). Do **not** create a
> `## [x.y.z]` heading and do **not** add to a numbered version. Pull requests go to `dev`.
>
> **Maintainer:** To cut a release, on `dev` move these entries under a new
> `## [x.y.z] - YYYY-MM-DD` heading, set the same version in `Cargo.toml`, run `cargo check` so
> `Cargo.lock` follows, and leave `[Unreleased]` empty. Then open a pull request from `dev` to
> `main`.

### Major Feature

### Minor Feature

### Bug Fixes

### Miscellaneous

## [1.0.0] - 2026-12-19

### Major Feature

- First public release of TermAI: a fast, native terminal and SSH client with AI built in.
