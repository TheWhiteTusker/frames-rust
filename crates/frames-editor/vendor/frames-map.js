// The editor's side of maps: draws the world with MapLibre in the frame's colours, holds one pin,
// and takes the picture that screens show. Screens never load this.
(() => {
  const base = "/vendor/";
  let library;

  // MapLibre is large, so it is only fetched when a map dialog is first opened.
  function load() {
    library ??= new Promise((resolve, reject) => {
      const css = document.createElement("link");
      css.rel = "stylesheet";
      css.href = base + "maplibre-gl.css";
      document.head.append(css);
      const script = document.createElement("script");
      script.src = base + "maplibre-gl.js";
      const failed = () => {
        library = undefined;
        reject(new Error("The map could not be loaded"));
      };
      // Reads map files kept on this server, a part at a time.
      script.onload = () => {
        const files = document.createElement("script");
        files.src = base + "pmtiles.js";
        files.onload = () => {
          window.maplibregl.addProtocol("pmtiles", new window.pmtiles.Protocol().tile);
          resolve(window.maplibregl);
        };
        files.onerror = failed;
        document.head.append(files);
      };
      script.onerror = failed;
      document.head.append(script);
    });
    return library;
  }

  const rgb = (hex) => {
    let h = String(hex).replace("#", "");
    if (h.length === 3) h = [...h].map((c) => c + c).join("");
    const n = parseInt(h.slice(0, 6), 16);
    return Number.isNaN(n) ? [128, 128, 128] : [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  };
  // `t` of the way from one colour to another.
  const mix = (a, b, t) => {
    const x = rgb(a), y = rgb(b);
    return "#" + x.map((v, i) => Math.round(v + (y[i] - v) * t).toString(16).padStart(2, "0")).join("");
  };

  // Land, water, roads and names are all shades between the brand's background and text colours.
  // The accent colour is left for the pin.
  function layersFor(source, colours, from) {
    const { bg, text } = colours;
    const protomaps = source.schema === "protomaps";
    const shade = (t) => mix(bg, text, t);
    const names = protomaps
      ? ["coalesce", ["get", "name:en"], ["get", "name"]]
      : ["coalesce", ["get", "name_en"], ["get", "name:latin"], ["get", "name"]];
    const fill = (id, layer, colour, filter) => ({
      id, type: "fill", source: from, "source-layer": layer,
      paint: { "fill-color": colour }, ...(filter ? { filter } : {}),
    });
    const line = (id, layer, colour, width, filter, minzoom) => ({
      id, type: "line", source: from, "source-layer": layer,
      layout: { "line-cap": "round", "line-join": "round" },
      paint: { "line-color": colour, "line-width": ["interpolate", ["exponential", 1.4], ["zoom"], 5, width / 4, 18, width * 6] },
      ...(filter ? { filter } : {}), ...(minzoom ? { minzoom } : {}),
    });
    const label = (id, layer, size, strength, filter, extra = {}, layout = {}) => ({
      id, type: "symbol", source: from, "source-layer": layer,
      layout: { "text-field": names, "text-font": [source.font], "text-size": size, "text-max-width": 8, ...layout },
      paint: { "text-color": shade(strength), "text-halo-color": bg, "text-halo-width": 1.5 },
      ...(filter ? { filter } : {}), ...extra,
    });
    const of = (key, ...values) => ["match", ["get", key], values, true, false];

    const layers = [];
    if (protomaps) {
      layers.push(
        fill("earth", "earth", bg),
        fill("green", "landuse", shade(0.05), of("kind", "park", "forest", "wood", "grass")),
        fill("water", "water", shade(0.16)),
        fill("buildings", "buildings", shade(0.08)),
        line("paths", "roads", shade(0.12), 0.6, of("kind", "path"), 14),
        line("streets", "roads", shade(0.18), 1, of("kind", "minor_road", "other"), 11),
        line("roads", "roads", shade(0.26), 1.6, of("kind", "major_road"), 8),
        line("highways", "roads", shade(0.36), 2.2, of("kind", "highway"), 4),
        line("borders", "boundaries", shade(0.4), 0.4, of("kind", "country", "region")),
        label("street-names", "roads", 12, 0.7, null, { minzoom: 13 }, { "symbol-placement": "line" }),
        label("places", "places", 12, 0.75, of("kind", "neighbourhood", "macrohood"), { minzoom: 11 }),
        label("towns", "places", 14, 0.9, of("kind", "locality"), { minzoom: 4 }),
        label("regions", "places", 13, 0.65, of("kind", "region"), { minzoom: 4, maxzoom: 8 }),
        label("countries", "places", 14, 1, of("kind", "country"), { maxzoom: 7 }),
      );
    } else {
      layers.push(
        fill("green", "landcover", shade(0.05), of("class", "wood", "grass", "farmland")),
        fill("park", "park", shade(0.05)),
        fill("water", "water", shade(0.16)),
        line("rivers", "waterway", shade(0.16), 0.8),
        fill("buildings", "building", shade(0.08)),
        line("paths", "transportation", shade(0.12), 0.6, of("class", "path", "track"), 14),
        line("streets", "transportation", shade(0.18), 1, of("class", "minor", "service"), 11),
        line("roads", "transportation", shade(0.26), 1.6, of("class", "primary", "secondary", "tertiary"), 8),
        line("highways", "transportation", shade(0.36), 2.2, of("class", "motorway", "trunk"), 4),
        line("borders", "boundary", shade(0.4), 0.4, ["all", ["<=", ["get", "admin_level"], 4], ["!=", ["get", "maritime"], 1]]),
        label("street-names", "transportation_name", 12, 0.7, null, { minzoom: 13 }, { "symbol-placement": "line" }),
        label("water-names", "water_name", 12, 0.6),
        label("places", "place", 12, 0.75, of("class", "suburb", "neighbourhood", "village", "quarter"), { minzoom: 11 }),
        label("towns", "place", 14, 0.9, of("class", "town"), { minzoom: 8 }),
        label("cities", "place", 15, 1, of("class", "city"), { minzoom: 4 }),
        label("regions", "place", 13, 0.65, of("class", "state"), { minzoom: 4, maxzoom: 8 }),
        label("countries", "place", 14, 1, of("class", "country"), { maxzoom: 7 }),
      );
    }
    return layers.map((l) => ({ ...l, id: `${from}-${l.id}` }));
  }

  const here = (url) => (url.startsWith("/") ? location.origin + url : url);

  // One hosted source, or one per installed file: the backdrop world first, then regions over it.
  function style(source, colours) {
    const files = source.tiles
      ? [{ url: source.tiles }]
      : source.files.map((f) => ({ ...f, url: "pmtiles://" + here(f.url) }));
    if (!files.length) throw new Error("Map data isn't installed yet");
    const water = source.schema === "protomaps" ? mix(colours.bg, colours.text, 0.16) : colours.bg;
    const sources = {};
    const layers = [{ id: "sea", type: "background", paint: { "background-color": water } }];
    files.forEach((file, i) => {
      sources[`m${i}`] = { type: "vector", url: file.url };
      layers.push(...layersFor(source, colours, `m${i}`));
    });
    return { version: 8, glyphs: here(source.glyphs), sources, layers };
  }

  function pinElement(colours, name) {
    const el = document.createElement("div");
    el.className = "fx-map-pin";
    el.innerHTML = `<svg viewBox="-16 -45 32 46" width="32" height="46"><path d="M0 0C-4-10-15-17-15-29a15 15 0 1 1 30 0C15-17 4-10 0 0Z"/><circle cx="0" cy="-29" r="5.5"/></svg><span></span>`;
    el.querySelector("path").style.cssText = `fill:${colours.accent};stroke:${colours.bg};stroke-width:2`;
    el.querySelector("circle").style.fill = colours.accentText;
    const span = el.querySelector("span");
    span.textContent = name;
    span.style.cssText = `color:${colours.text};background:${colours.bg}`;
    return el;
  }

  // The size of view the picture is taken of, and how many picture pixels cover one of its pixels,
  // for a picture twice the frame's size (but no side over 4096).
  function pictureSize(frameWidth, frameHeight) {
    const width = Math.round(frameWidth / 2), height = Math.round(frameHeight / 2);
    return { width, height, ratio: Math.min(4, 4096 / Math.max(width, height)) };
  }

  async function open(element, json) {
    const options = JSON.parse(json);
    const [maplibre, source] = await Promise.all([
      load(),
      fetch("/api/map/source").then((r) => r.json()),
    ]);
    const { colours } = options;
    const size = pictureSize(options.frameWidth, options.frameHeight);
    const look = style(source, colours);
    const shown = () => element.clientWidth || size.width;
    const saved = options.view;
    const map = new maplibre.Map({
      container: element,
      style: look,
      // A saved view fills this box exactly as it filled the picture.
      center: saved ? [saved.center_lon, saved.center_lat] : [20, 20],
      zoom: saved ? saved.zoom + Math.log2(shown() / saved.width) : 0.6,
      attributionControl: false,
      dragRotate: false,
      pitchWithRotate: false,
    });
    map.touchZoomRotate.disableRotation();
    let pin = null, marker = null;

    function place(lat, lon, name) {
      marker?.remove();
      pin = { lat, lon };
      marker = new maplibre.Marker({ element: pinElement(colours, name), anchor: "bottom" })
        .setLngLat([lon, lat])
        .addTo(map);
      // The marker's box includes the name; the point of the pin is what sits on the place.
      marker.setOffset([marker.getElement().offsetWidth / 2 - 16, 0]);
    }
    if (saved) place(saved.pin_lat, saved.pin_lon, options.label);

    return {
      show(json, name) {
        const found = JSON.parse(json);
        place(found.lat, found.lon, name);
        const b = found.bounds;
        if (b) {
          map.fitBounds([[b[2], b[0]], [b[3], b[1]]], { padding: 40, maxZoom: 15.5, duration: 0 });
        } else {
          map.jumpTo({ center: [found.lon, found.lat], zoom: 15 });
        }
        map.setCenter([found.lon, found.lat]);
      },
      label(name) {
        const span = marker?.getElement().querySelector("span");
        if (span) {
          span.textContent = name;
          marker.setOffset([marker.getElement().offsetWidth / 2 - 16, 0]);
        }
      },
      async save() {
        if (!pin) throw new Error("Search for a place first, to put the pin on the map");
        const centre = map.getCenter();
        const view = {
          center_lat: centre.lat,
          center_lon: centre.wrap().lng,
          zoom: Math.max(0, map.getZoom() + Math.log2(size.width / shown())),
          pin_lat: pin.lat,
          pin_lon: pin.lon,
          width: size.width,
          height: size.height,
        };
        const id = await picture(maplibre, look, view, size.ratio);
        return JSON.stringify({ id, view });
      },
      close() {
        map.remove();
      },
    };
  }

  // Draws the view again off screen at the picture's size, and stores it in Media.
  async function picture(maplibre, look, view, ratio) {
    const box = document.createElement("div");
    box.style.cssText = `position:fixed;left:-20000px;top:0;width:${view.width}px;height:${view.height}px`;
    document.body.append(box);
    let map;
    try {
      let failed = false;
      map = new maplibre.Map({
        container: box,
        style: look,
        center: [view.center_lon, view.center_lat],
        zoom: view.zoom,
        interactive: false,
        attributionControl: false,
        fadeDuration: 0,
        pixelRatio: ratio,
        maxCanvasSize: [4096, 4096],
        canvasContextAttributes: { preserveDrawingBuffer: true },
      });
      map.on("error", () => (failed = true));
      await new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error("The map took too long to draw. Try again.")), 45000);
        map.once("idle", () => {
          clearTimeout(timer);
          resolve();
        });
      });
      if (failed) throw new Error("Some of the map data did not load. Try again.");
      const blob = await new Promise((r) => map.getCanvas().toBlob(r, "image/png"));
      if (!blob) throw new Error("The map picture could not be made");
      const form = new FormData();
      form.append("file", blob, "map.png");
      const response = await fetch("/api/media", { method: "POST", body: form });
      if (!response.ok) throw new Error("The map picture could not be saved");
      return (await response.json()).pop().id;
    } finally {
      map?.remove();
      box.remove();
    }
  }

  window.framesMap = { open };
})();
