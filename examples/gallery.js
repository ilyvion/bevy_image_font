// Shows the example named by the page's `example` query parameter, or the
// overview of all examples without one.

const SOURCE_URL = "https://github.com/ilyvion/bevy_image_font/blob/main/examples";

const examples = await (await fetch("examples.json")).json();

const overview = document.getElementById("overview");
const viewer = document.getElementById("viewer");
const frame = document.getElementById("example-frame");

/** The URL of the page that runs the example named `name`. */
function runUrl(name) {
    return `run/?example=${encodeURIComponent(name)}`;
}

/** The URL of this page showing the example named `name`. */
function pageUrl(name) {
    return `?example=${encodeURIComponent(name)}`;
}

/**
 * The example's thumbnail, or an empty placeholder if the thumbnail can't be
 * loaded.
 */
function thumbnail(example) {
    const image = document.createElement("img");
    image.className = "thumbnail";
    image.src = `thumbnails/${example.name}.png`;
    image.alt = "";
    image.loading = "lazy";
    image.addEventListener("error", () => {
        const placeholder = document.createElement("div");
        placeholder.className = "thumbnail";
        image.replaceWith(placeholder);
    });
    return image;
}

/** A link to the example that shows it on this page. */
function exampleLink(example, withDescription) {
    const link = document.createElement("a");
    link.href = pageUrl(example.name);
    link.dataset.example = example.name;
    link.append(thumbnail(example));

    const title = document.createElement("span");
    title.className = "title";
    title.textContent = example.title;
    link.append(title);

    if (withDescription) {
        const description = document.createElement("span");
        description.className = "description";
        description.textContent = example.description;
        link.append(description);
    }

    link.addEventListener("click", (event) => {
        if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey) {
            return;
        }
        event.preventDefault();
        history.pushState(null, "", link.href);
        show();
    });
    return link;
}

for (const example of examples) {
    const card = document.createElement("li");
    card.append(exampleLink(example, true));
    document.getElementById("example-grid").append(card);

    const item = document.createElement("li");
    item.append(exampleLink(example, false));
    document.getElementById("example-list").append(item);
}

/**
 * Loads `url` in the example frame, which stops the example running in it: a
 * running Bevy app can't be stopped any other way. The frame's navigation
 * replaces its history entry, so the browser's history only holds this page's
 * URLs.
 */
function loadFrame(url) {
    if (frame.contentWindow.location.href !== url) {
        frame.contentWindow.location.replace(url);
    }
}

/** Shows what the page's URL asks for. */
function show() {
    const name = new URLSearchParams(location.search).get("example");
    const example = examples.find((candidate) => candidate.name === name);

    const unknown = document.getElementById("unknown-example");
    unknown.hidden = name === null || example !== undefined;
    unknown.textContent = `There is no example named “${name}”.`;

    if (example === undefined) {
        document.title = "bevy_image_font examples";
        loadFrame("about:blank");
        viewer.hidden = true;
        overview.hidden = false;
        return;
    }

    document.title = `${example.title} – bevy_image_font examples`;
    document.getElementById("example-title").textContent = example.title;
    document.getElementById("example-description").textContent = example.description;
    document.getElementById("example-source").href = `${SOURCE_URL}/${example.name}.rs`;
    document.getElementById("example-alone").href = runUrl(example.name);

    const controls = document.getElementById("example-controls");
    controls.replaceChildren(
        ...(example.controls ?? []).map((control) => {
            const item = document.createElement("li");
            const [keys, action] = control.split(": ");
            const kbd = document.createElement("kbd");
            kbd.textContent = keys;
            item.append(kbd, ` ${action}`);
            return item;
        })
    );

    for (const link of document.querySelectorAll("#example-list a")) {
        if (link.dataset.example === example.name) {
            link.setAttribute("aria-current", "page");
            link.scrollIntoView({ block: "nearest" });
        } else {
            link.removeAttribute("aria-current");
        }
    }

    frame.title = `${example.title} example`;
    loadFrame(new URL(runUrl(example.name), location.href).href);

    overview.hidden = true;
    viewer.hidden = false;
}

frame.addEventListener("load", () => frame.contentWindow?.focus());
document
    .getElementById("example-fullscreen")
    .addEventListener("click", () => frame.requestFullscreen());
window.addEventListener("popstate", show);

show();
