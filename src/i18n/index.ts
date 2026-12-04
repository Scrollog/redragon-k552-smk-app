import en from "./en.json";
import ptBR from "./pt-BR.json";

export type TextKey = keyof typeof ptBR;

// To add a language: add its file here. A test checks that no text is missing.
export const languages: Record<string, Record<TextKey, string>> = { "pt-BR": ptBR, en };

/** The name of each language, in that language, for the language choice. */
export const languageNames: Record<string, string> = { "pt-BR": "Português", en: "English" };

const fallback = "en";
const STORED = "language";

/** The language the user chose in the app, or null to follow Windows. */
export function chosenLanguage(): string | null {
  try {
    const stored = localStorage.getItem(STORED);
    return stored && languages[stored] ? stored : null;
  } catch {
    return null;
  }
}

/** Stores the choice (null follows Windows) and reloads the screens in that language. */
export function chooseLanguage(tag: string | null) {
  try {
    if (tag) localStorage.setItem(STORED, tag);
    else localStorage.removeItem(STORED);
  } catch {
    return; // nothing to reload into
  }
  location.reload();
}

/** The first language of Windows that the app has: "pt-PT" gets pt-BR, "en-GB" gets en. */
export function pick(wanted: readonly string[]): string {
  for (const tag of wanted) {
    if (languages[tag]) return tag;
    const base = tag.split("-")[0].toLowerCase();
    const near = Object.keys(languages).find((name) => name.split("-")[0] === base);
    if (near) return near;
  }
  return fallback;
}

/** Language of the screens, also for dates. */
export const locale = chosenLanguage() ?? pick(typeof navigator === "undefined" ? [] : (navigator.languages ?? []));
const texts = languages[locale];
if (typeof document !== "undefined") document.documentElement.lang = locale;

export function t(key: TextKey, values: Record<string, string | number> = {}): string {
  return texts[key].replace(/\{(\w+)\}/g, (all, name) => String(values[name] ?? all));
}

/** For keys built at run time, such as error codes. */
export function tOr(key: string, other: string): string {
  return key in texts ? texts[key as TextKey] : other;
}
