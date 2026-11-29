// Keep these locale codes and endonyms in sync with the web language picker.
export const LOCALE_LABELS = {
  en: "English",
  zh: "简体中文",
  "zh-TW": "繁體中文",
  ja: "日本語",
  ko: "한국어",
  ru: "Русский",
  es: "Español",
  fr: "Français",
  de: "Deutsch",
  pt: "Português",
} as const;

export type Locale = keyof typeof LOCALE_LABELS;
export type Language = "system" | Locale;

export function resolveLocale(language: Language, preferred: readonly string[]): Locale {
  if (language !== "system") return language;

  for (const tag of preferred) {
    const [base, ...subtags] = tag.toLowerCase().split("-");
    if (base === "zh") {
      if (subtags.includes("hans")) return "zh";
      return subtags.some((part) => ["hant", "tw", "hk", "mo"].includes(part)) ? "zh-TW" : "zh";
    }
    if (Object.hasOwn(LOCALE_LABELS, base)) return base as Locale;
  }
  return "en";
}
