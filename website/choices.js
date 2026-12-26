// The language and the theme a visitor chose. This runs before the page is drawn, so that it does
// not change under their eyes. Without it, the page is in the language of its address and as light
// or dark as the system is.
const root = document.documentElement;

/** What the browser remembers for this website, or nothing when it may not remember. */
const remembered = (name) => {
  try {
    return localStorage.getItem(name);
  } catch {
    return null;
  }
};

/** Have the browser remember something, when it may. */
const remember = (name, value) => {
  try {
    localStorage.setItem(name, value);
  } catch {
    // It is chosen for now, then.
  }
};

/** Make the page light, dark, or as the system is. */
const show = (theme) => {
  if (theme === "light" || theme === "dark") {
    root.dataset.theme = theme;
  } else {
    delete root.dataset.theme;
  }
};

show(remembered("theme"));

// Whoever comes to the first page gets it in the language they chose, or else in their own.
if (location.pathname === "/") {
  const pages = [...document.querySelectorAll('link[rel="alternate"]:not([hreflang="x-default"])')];
  const chosen = remembered("language");
  const full = (language) => new Intl.Locale(language).maximize();
  const page = (chosen ? [chosen] : navigator.languages)
    .map(full)
    .map((wanted) => pages.find(({ hreflang }) => full(hreflang).language === wanted.language && full(hreflang).script === wanted.script))
    .find(Boolean);

  if (page && page.hreflang !== root.lang) {
    location.replace(new URL(page.href).pathname + location.hash);
  }
}

addEventListener("DOMContentLoaded", () => {
  const language = document.getElementById("language");
  const theme = document.getElementById("theme");

  language.addEventListener("change", () => {
    remember("language", language.selectedOptions[0].lang);
    location.href = language.value;
  });

  document.getElementById("theme-choice").hidden = false;
  theme.value = root.dataset.theme ?? "system";
  theme.addEventListener("change", () => {
    remember("theme", theme.value);
    show(theme.value);
  });
});
