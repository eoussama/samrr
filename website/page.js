// What moves on the first page, and what can be tried there. All of it can be read without this.
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const pause = (time) => new Promise((done) => setTimeout(done, time));

// What the window of Samrr says, in the language of the page.
const words = JSON.parse(document.getElementById("words")?.textContent ?? "{}");
const language = document.documentElement.lang;
const wayToCount = new Intl.PluralRules(language);
const dates = new Intl.DateTimeFormat(language === "en" ? "en-GB" : language, {
  day: "numeric",
  month: "short",
  year: "numeric",
  numberingSystem: "latn",
});

/** A text of the window, with what goes into it. What runs the other way does not mix with it. */
const say = (name, values = {}) => words[name].replace(/{(\w+)}/g, (_, key) => `\u2068${values[key]}\u2069`);

/** The one of its texts about so many of something. */
const count = (name, number, values = {}) => {
  const own = `${name}.${wayToCount.select(number)}`;

  return say(own in words ? own : `${name}.other`, { ...values, number });
};

/** Do something once an element is in sight. */
const onceSeen = (element, act, part = 0.35) => {
  new IntersectionObserver(
    (entries, observer) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        observer.disconnect();
        act();
      }
    },
    { threshold: part },
  ).observe(element);
};

/** Offer the download for the system of the visitor first. */
const offerDownload = () => {
  const agent = navigator.userAgent;

  // A tablet from Apple says that it is a Mac, but can be touched.
  const isPhone = /Android|iPhone|iPad|Mobile/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1);
  const system = isPhone ? undefined : ["windows", "mac", "linux"].find((name) => new RegExp(name, "i").test(agent));
  const own = document.querySelector(`[data-system="${system}"]`);

  if (own) {
    const button = document.getElementById("download");

    own.classList.add("own");
    button.href = own.querySelector("a").href;
    button.textContent = button.dataset[system];
    document.getElementById("others").hidden = false;
  }
};

/** A Samrr that works, on a game that is made up. It plays by itself until somebody takes over. */
const tryOut = (app) => {
  const find = (name) => app.querySelector(`[data-${name}]`);
  const button = (name) => app.querySelector(`[data-do="${name}"]`);
  const buttons = [...app.querySelectorAll(".app-row[aria-pressed]")];
  const rows = buttons.map((element) => {
    const { date } = element.querySelector("[data-now]").dataset;

    return {
      element,
      name: element.querySelector("b").textContent,
      date: date ? dates.format(new Date(`${date}T12:00`)) : null,
      selected: false,
      changed: false,
    };
  });
  const today = dates.format(new Date());
  let before = null;
  let busy = false;

  const draw = () => {
    const changed = rows.filter((row) => row.changed);
    const lost = changed.filter((row) => row.date).length;
    const chosen = rows.filter((row) => row.selected);

    for (const row of rows) {
      const after = row.element.querySelector("[data-after]");

      row.element.setAttribute("aria-pressed", row.selected);
      row.element.querySelector("[data-now]").textContent = row.date ? say("now.unlocked", { date: row.date }) : say("locked");
      row.element.querySelector(".cover").classList.toggle("faded", !row.date);
      after.textContent = row.changed ? say(row.date ? "after.locked" : "after.unlocked") : "";
      after.className = row.changed ? (row.date ? "bad" : "good") : "";
    }

    button("unlock").disabled = busy || !chosen.some((row) => !row.date);
    button("lock").disabled = busy || !chosen.some((row) => row.date);
    button("store").disabled = busy || changed.length === 0;
    button("store").textContent = changed.length ? count("store.number", changed.length) : say("store");
    find("hint").textContent = chosen.length ? count("achievements.selected", chosen.length) : say("achievements.select");
    find("count").textContent = say("progress", { unlocked: rows.filter((row) => row.date).length, total: rows.length });
    find("title").textContent = changed.length ? count("changes.unstored", changed.length) : say("changes.none");
    find("explanation").textContent = say(changed.length ? "changes.text" : "changes.none.text");
    find("warning").hidden = lost === 0;
    find("warning").textContent = count("changes.dates", lost);

    // Only what is new moves in, so the others stay as they are.
    const list = find("changes");
    for (const item of [...list.children]) {
      if (!changed.some((row) => row.name === item.dataset.name)) item.remove();
    }
    for (const row of changed) {
      if ([...list.children].some((item) => item.dataset.name === row.name)) continue;

      const item = document.createElement("div");
      const words = document.createElement("span");
      const name = document.createElement("b");
      const what = document.createElement("small");
      const drop = document.createElement("button");

      item.dataset.name = row.name;
      name.textContent = row.name;
      what.textContent = row.date ? say("changes.lock.loses", { date: row.date }) : say("unlock");
      what.className = row.date ? "bad" : "good";
      drop.type = "button";
      drop.textContent = "×";
      drop.setAttribute("aria-label", say("undo.change", { name: row.name }));
      drop.addEventListener("click", () => {
        row.changed = false;
        draw();
      });
      words.append(name, what);
      item.append(words, drop);
      list.append(item);
    }
  };

  const tell = (text, canUndo) => {
    find("done").hidden = !text;
    find("done").firstElementChild.textContent = text;
    button("undo").hidden = !canUndo;
  };

  const change = (unlock) => {
    for (const row of rows.filter((row) => row.selected)) {
      if (Boolean(row.date) !== unlock) row.changed = true;
      row.selected = false;
    }
    tell("");
    draw();
  };

  const store = async () => {
    const changed = rows.filter((row) => row.changed);

    find("question").hidden = true;
    busy = true;
    draw();
    await pause(700);
    before = rows.map((row) => row.date);
    for (const row of changed) {
      row.date = row.date ? null : today;
      row.changed = false;
      row.element.classList.remove("stored");
      void row.element.offsetWidth;
      row.element.classList.add("stored");
    }
    busy = false;
    tell(count("done.stored", changed.length), true);
    draw();
  };

  const acts = {
    unlock: () => change(true),
    lock: () => change(false),
    cancel: () => {
      find("question").hidden = true;
      button("store").focus({ preventScroll: true });
    },
    confirm: store,
    store: () => {
      const lost = rows.filter((row) => row.changed && row.date);

      if (lost.length === 0) return store();

      const all = rows.filter((row) => row.changed).length;
      app.querySelector("#question").textContent = count("ask.store", all, { game: "Lantern Keep" });
      const loses = lost.length === 1 ? say("ask.lose.this.date", lost[0]) : count("ask.lose.many", lost.length);
      app.querySelector("#answer").textContent = `${loses} ${say("ask.lose.end")}`;
      button("confirm").textContent = count("ask.store.go", lost.length);
      find("question").hidden = false;
      button("cancel").focus({ preventScroll: true });
    },
    undo: () => {
      const undone = rows.filter((row, place) => row.date !== before[place]).length;

      rows.forEach((row, place) => {
        row.date = before[place];
        row.changed = false;
      });
      tell(count("done.undone", undone), false);
      draw();
    },
  };

  for (const [name, act] of Object.entries(acts)) button(name).addEventListener("click", act);
  for (const row of rows) {
    row.element.addEventListener("click", () => {
      if (busy) return;
      row.selected = !row.selected;
      draw();
    });
  }
  draw();

  if (still) return;

  // What plays by itself: a pointer that does what a player would, over and over.
  const pointer = find("pointer");
  let playing = true;
  const stop = () => {
    playing = false;
    pointer.toggleAttribute("hidden", true);
  };
  app.addEventListener("pointerdown", stop, { once: true });
  app.addEventListener("keydown", stop, { once: true });

  const click = async (element) => {
    if (!playing) return;

    const frame = app.getBoundingClientRect();
    const place = element.getBoundingClientRect();
    const x = place.left - frame.left + Math.min(place.width * 0.5, 150);
    const y = place.top - frame.top + place.height * 0.6;

    pointer.style.transform = `translate(${x}px, ${y}px)`;
    await pause(760);
    if (!playing) return;
    pointer.classList.add("pressed");
    element.click();
    await pause(170);
    pointer.classList.remove("pressed");
    await pause(260);
  };

  const play = async () => {
    pointer.toggleAttribute("hidden", false);
    await pause(700);
    while (playing) {
      await click(buttons[3]);
      await click(buttons[5]);
      await click(button("unlock"));
      await pause(900);
      await click(button("store"));
      await pause(2600);
      await click(button("undo"));
      await pause(1700);
      if (playing) tell("");
      await pause(600);
    }
  };
  onceSeen(app, play, 0.5);
};

/** A library that is searched as in Samrr. It types a few letters itself, once. */
const searchLibrary = (shelf) => {
  const field = shelf.querySelector("input");
  const games = [...shelf.querySelectorAll("li")];

  const search = () => {
    const wanted = field.value.trim().toLowerCase();
    const from = new Map(games.filter((game) => !game.hidden).map((game) => [game, game.getBoundingClientRect()]));

    for (const game of games) game.hidden = !game.textContent.toLowerCase().includes(wanted);
    if (still) return;

    // Each goes from where it was to where it is now, and one that was not there comes up.
    for (const game of games.filter((game) => !game.hidden)) {
      const was = from.get(game);
      const is = game.getBoundingClientRect();
      const moves = was
        ? [{ transform: `translate(${was.left - is.left}px, ${was.top - is.top}px)` }, { transform: "none" }]
        : [{ opacity: 0, transform: "scale(0.92)" }, { opacity: 1, transform: "none" }];

      game.animate(moves, { duration: 420, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" });
    }
  };
  field.addEventListener("input", search);
  if (still) return;

  let own = true;
  field.addEventListener("pointerdown", () => (own = false), { once: true });
  field.addEventListener("keydown", () => (own = false), { once: true });
  onceSeen(shelf, async () => {
    await pause(500);
    for (const text of ["l", "la", "lan", "lant", "lan", "la", "l", "", "k", "ke", "k", ""]) {
      if (!own) return;
      field.value = text;
      search();
      await pause(text === "lant" || text === "ke" ? 1900 : 170);
    }
  }, 0.4);
};

/** A statistic that is given more than the game allows. */
const refuse = (card) => {
  if (still) return;

  const value = card.querySelector("[data-value]");
  const note = card.querySelector("[data-note]");
  const will = say("statistics.will", { value: 9 });
  const wrong = say("statistics.wrong", { problem: say("wrong.high", { max: 40 }) });
  const steps = [["4", will], ["40", will], ["400", wrong]];

  onceSeen(card, async () => {
    for (;;) {
      await pause(900);
      for (const [text, says] of steps) {
        value.textContent = text;
        note.textContent = says;
        card.classList.toggle("wrong", text === "400");
        await pause(430);
      }
      await pause(3200);
      value.textContent = "9";
      note.textContent = say("rule.between", { min: 0, max: 40 });
      card.classList.remove("wrong");
    }
  }, 0.6);
};

/** A terminal that is typed in. */
const typeOut = (terminal) => {
  if (still) return;

  const lines = [...terminal.children].map((line) => [line, line.textContent]);

  // Its place is kept, so that nothing jumps.
  terminal.style.minHeight = `${terminal.offsetHeight}px`;
  for (const [line] of lines) line.textContent = "";
  onceSeen(terminal, async () => {
    for (const [line, text] of lines) {
      if (line.className === "said") {
        await pause(380);
        line.textContent = text;
        await pause(520);
        continue;
      }
      line.classList.add("typing");
      for (const letter of text) {
        line.textContent += letter;
        await pause(26);
      }
      line.classList.remove("typing");
    }
  }, 0.5);
};

const there = (id, act) => {
  const element = document.getElementById(id);

  if (element) act(element);
};

there("get", offerDownload);
there("try", tryOut);
there("library", searchLibrary);
there("fit", refuse);
there("terminal", typeOut);
there("scene", (scene) => {
  if (!still) {
    scene.classList.add("waiting");
    onceSeen(scene, () => scene.classList.remove("waiting"), 0.35);
  }
});
