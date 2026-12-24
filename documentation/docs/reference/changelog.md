# Changelog

The full, current changelog is
[`CHANGELOG.md`](https://github.com/skelf-labs/numaperf/blob/main/CHANGELOG.md)
in the repository; each version also has a
[GitHub release](https://github.com/skelf-labs/numaperf/releases).

## Version History

| Version | Date | Highlights |
|---------|------|------------|
| [0.2.1](https://github.com/skelf-labs/numaperf/releases/tag/v0.2.1) | 2026-12-24 | hwloc cross-check example and CI job, documentation site on GitHub Pages, README quick start fixed and compiled as a doctest |
| [0.2.0](https://github.com/skelf-labs/numaperf/releases/tag/v0.2.0) | 2026-12-24 | Tokio and Rayon per-node examples, `CLAIMS.md`, soft-mode `mbind` fix, maintained by Skelf Labs |
| 0.1.0 | 2026-05-09 | Initial release |

---

## Versioning Policy

numaperf follows [Semantic Versioning](https://semver.org/). Before 1.0, a
minor release (0.x.0) may contain breaking changes and a patch release (0.x.y)
does not:

- **MAJOR**: Breaking API changes
- **MINOR**: New features, backward compatible
- **PATCH**: Bug fixes, backward compatible

### Stability Guarantees

- **Stable API**: All public items in the `numaperf` facade crate
- **Unstable API**: Items marked with `#[doc(hidden)]` or in `-internal` crates

### Minimum Supported Rust Version (MSRV)

- Current MSRV: **1.70** (`rust-version` in `Cargo.toml`)
- MSRV bumps are considered minor version changes

---

## Reporting Issues

Found a bug or have a feature request?

1. Check [existing issues](https://github.com/skelf-labs/numaperf/issues)
2. Open a new issue with:
   - numaperf version
   - Rust version
   - Operating system and kernel version
   - Minimal reproduction case

---

## Contributing

See [CONTRIBUTING.md](https://github.com/skelf-labs/numaperf/blob/main/CONTRIBUTING.md) for guidelines.
