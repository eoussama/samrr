# Contributing to Samrr

Thank you for your interest in contributing to **Samrr**! We appreciate your help in making the project better.

Before you start contributing, please take a moment to review this guide, which outlines the process for contributing and the community guidelines we follow.

## Code of Conduct

We have a [Code of Conduct](CODE_OF_CONDUCT.md) that we expect all contributors to adhere to. Please read it and make sure you understand and follow it in all your interactions within our project.

## Getting Started

- If you are new to our project, please review our [README](README.md) for an overview of the project and how to get started.

- Check our [Issues](https://to.ouss.es/samrr/support) to find tasks that need assistance or to report any bugs or feature requests.

- For security vulnerabilities, do **not** open an issue. Follow the [Security Policy](SECURITY.md) instead.

## Development Setup

The [README](README.md#development) lists what has to be installed. Before opening a pull request, make sure everything passes:

```bash
cargo xtask check
```

It runs the dependency audit, format check, lint, tests and release build, in that order. No test needs Steam: they run against a client library of their own, and never change anything on an account.

A change to `samrr-steam`, `samrr-locate` or the files Samrr reads also needs a look at the real thing. Say in the pull request which system you tried it on, and what `samrr-cli doctor` prints.

## Conventions

- The project is a Cargo workspace. A package under `crates/` stands alone: it declares what it depends on, tests itself, and is used only through what its `lib.rs` exports. The apps under `apps/` bring the packages together.
- A module holds one kind of thing, and its `mod.rs` exports all of it: `consts`, `errors`, `types`, `helpers`.
- Unsafe code stays in `samrr-steam`, and each piece of it says why it is safe.
- Everything has a comment that says what it is for, private or not.
- What is decided about a game is decided in `samrr-core`, where it is tested without a window.
- What the window says is in `apps/desktop/texts`, one file for each language, and what the website says in `website/texts`. A new text goes in all of them, which the tests make sure of. If you speak one of the languages and something sounds odd, a correction is very welcome.

## How to Contribute

1. Fork the repository to your GitHub account.

2. Create a new branch for your contribution:

   ```bash
   git checkout -b feat/your-feature-name
   ```

3. Make your changes, keeping each commit focused on a single concern.

4. Commit your changes with a clear, descriptive message:

   ```bash
   git commit -m "feat: add your feature"
   ```

5. Push the branch to your fork:

   ```bash
   git push origin feat/your-feature-name
   ```

6. Open a pull request against the `main` branch and fill out the pull request template.

## Pull Request Guidelines

- Link the issue your pull request addresses, if any.
- Keep pull requests small and focused; split unrelated changes into separate pull requests.
- Update the documentation when your change affects behavior or usage.
- Be responsive to review feedback.
