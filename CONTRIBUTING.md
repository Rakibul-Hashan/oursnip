# Contributing to OurSnip

Thanks for helping. OurSnip is free software under the GPL-3.0 license, and every kind of help is welcome: bug reports, ideas, testing on different Windows setups, translations, documentation and code.

## Report a bug or suggest something

Open an [issue](https://github.com/Rakibul-Hashan/oursnip/issues/new). For a bug, please include:

- your Windows version and the OurSnip version (Settings → Updates)
- what you did, what you expected and what happened
- a screenshot or a short recording, if it helps

Please do not paste private information in an issue.

## Run it locally

The steps are in the README under [Building from source](README.md#building-from-source). To work on the interface only, `npm run dev` serves the pages in a normal browser with the Rust calls mocked, so no Windows toolchain is needed.

Before you open a pull request, run:

```bash
npx tsc --noEmit
npx vite build
cd src-tauri && cargo test --lib
```

## Pull requests

1. Open an issue first for anything large, so we can agree on the idea before you spend time on it.
2. Keep one change per pull request, and keep it small enough to review.
3. Match the style of the code around your change.
4. Say what you tested, and on which Windows version. Windows-only parts (capture, recording, hooks) cannot be tested on Linux or macOS, so please say plainly what you could not test.
5. Do not change the version number or the changelog. The maintainer does that when releasing.

## A few things to know

- Never build a WebView window directly inside a UI event handler on Windows. It can deadlock. Use a thread.
- The app has a Simple mode by default and an Advanced switch. New options usually belong under Advanced.
- By contributing, you agree that your work is released under the same GPL-3.0 license as the rest of the project.

## Never commit secrets

The release signing key (`oursnip.key`) must never be shared or committed. If you find a secret in the repository, tell the maintainer privately instead of opening a public issue.
