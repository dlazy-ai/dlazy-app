import type { Locale } from "./locales";
import de from "./messages/de.json";
import es from "./messages/es.json";
import fr from "./messages/fr.json";
import ja from "./messages/ja.json";
import ko from "./messages/ko.json";
import pt from "./messages/pt.json";
import ru from "./messages/ru.json";
import zhTW from "./messages/zh-TW.json";

// English source text is the key. Keep interpolation markers in each translation.
const messages: Record<Exclude<Locale, "zh" | "en">, Record<string, string>> = {
  de, es, fr, ja, ko, pt, ru, "zh-TW": zhTW,
};

export function translate(locale: Locale, zh: string, en: string): string {
  if (locale === "zh") return zh;
  if (locale === "en") return en;
  const catalog = messages[locale];
  return Object.hasOwn(catalog, en) ? catalog[en] : locale === "zh-TW" ? zh : en;
}
