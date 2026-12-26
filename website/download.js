// Offers the download for the system of the visitor first. Without this, or on a system there is
// none for, the button leads to all of them.
const names = { windows: "Download for Windows", linux: "Download for Linux", mac: "Download for Mac (Apple chip)" };
const agent = navigator.userAgent;

// A tablet from Apple says that it is a Mac, but can be touched.
const isPhone = /Android|iPhone|iPad|Mobile/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1);
const system = isPhone ? undefined : Object.keys(names).find((name) => new RegExp(name, "i").test(agent));
const file = document.querySelector(`[data-system="${system}"] a`);

if (file) {
  const button = document.getElementById("download");

  button.href = file.href;
  button.textContent = names[system];
  document.getElementById("others").hidden = false;
}
