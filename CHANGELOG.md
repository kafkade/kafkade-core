# Changelog

All notable changes are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.0.1] - 2026-12-26

A **rehearsal** release: it practises sending a security fix to every app. It fixes no security problem.

### Added

- Vault format specification, version 0: sealed records, keys, recovery codes, backup files and what a reader must refuse. For test data only until it is final.
- Public list of affected and fixed versions in `security/affected.json`. It lists every release, and which security problems each one fixes.
- `kafkade-rehearsal` for Rust and `KafkadeRehearsal` for Swift: packages that do nothing, for rehearsing a security release. Don't use them; they will be removed.
