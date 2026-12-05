# prettier-plugin-rustylang

Official [Prettier](https://prettier.io/) plugin for formatting **Rusty** (`*.rusty`) hybrid language source files.

Repository: https://github.com/mohtasham-kali/rusty

## Installation

```bash
npm install --save-dev prettier prettier-plugin-rustylang
```

## Configuration

Add the plugin to `.prettierrc` (or `.prettierrc.json`):

```json
{
  "plugins": ["prettier-plugin-rustylang"],
  "tabWidth": 4
}
```

## CLI Usage

```bash
npx prettier --write "**/*.rusty"
```

## Features

- Binds strictly to the `.rusty` file extension and VS Code `rusty` language ID.
- Supports both `fn` and `def` functions, `async fn` / `async def`, `struct`, and `print` / `println`.
- Preserves relative Python indentation inside embedded `py { ... }` blocks while normalizing Rusty block indentation and whitespace.
- Respects Prettier `tabWidth` and `useTabs` options.

## License

MIT — Copyright (c) 2026 `mohtasham-kali`

