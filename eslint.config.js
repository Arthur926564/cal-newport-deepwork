import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      "dist",
      "target",
      "src-tauri",
      "src/bindings",
      ".devroot",
      "node_modules",
      "packaging/arch/src",
      "packaging/arch/pkg",
      "artifacts",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    languageOptions: { globals: globals.browser },
    plugins: { "react-hooks": reactHooks },
    rules: { ...reactHooks.configs.recommended.rules },
  },
  {
    // All IPC goes through src/lib so views stay testable and logic-free.
    files: ["src/views/**", "src/components/**", "src/App.tsx", "src/Mini.tsx"],
    rules: {
      "no-restricted-imports": ["error", { patterns: ["@tauri-apps/*"] }],
    },
  },
  { files: ["e2e/**", "scripts/**", "*.config.*"], languageOptions: { globals: globals.node } },
);
