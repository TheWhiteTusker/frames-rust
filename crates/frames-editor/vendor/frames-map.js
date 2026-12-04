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

  // The parts of a Protocol Buffers message: [field number, number or bytes].
  function* fields(bytes) {
    let i = 0;
    const varint = () => {
      let n = 0, scale = 1, byte;
      do {
        byte = bytes[i++];
        n += (byte & 127) * scale;
        scale *= 128;
      } while (byte & 128);
      return n;
    };
    while (i < bytes.length) {
      const key = varint(), kind = key & 7;
      if (kind === 0) yield [key >> 3, varint()];
      else {
        const length = kind === 2 ? varint() : kind === 5 ? 4 : 8;
        yield [key >> 3, bytes.subarray(i, (i += length))];
      }
    }
  }

  const packed = (bytes) => {
    const out = [];
    let n = 0, scale = 1;
    for (const byte of bytes) {
      n += (byte & 127) * scale;
      scale *= 128;
      if (!(byte & 128)) {
        out.push(n);
        n = 0;
        scale = 1;
      }
    }
    return out;
  };

  // The country names in one vector tile of a Protomaps file, as GeoJSON points.
  function countryPoints(data, z, x, y) {
    const text = (b) => new TextDecoder().decode(b);
    const found = [];
    for (const [, layer] of fields(data)) {
      const parts = [...fields(layer)];
      if (!parts.some(([f, v]) => f === 1 && text(v) === "places")) continue;
      const extent = parts.find(([f]) => f === 5)?.[1] ?? 4096;
      const keys = parts.filter(([f]) => f === 3).map(([, v]) => text(v));
      // Text and numbers (float, double, int, unsigned, zigzag); anything else is undefined.
      const values = parts.filter(([f]) => f === 4).map(([, v]) => {
        const [field, value] = fields(v).next().value ?? [];
        if (field === 1) return text(value);
        if (field === 2 || field === 3) {
          const view = new DataView(value.buffer, value.byteOffset, value.byteLength);
          return field === 2 ? view.getFloat32(0, true) : view.getFloat64(0, true);
        }
        if (field === 6) return value % 2 ? -(value + 1) / 2 : value / 2;
        return field === 4 || field === 5 ? value : undefined;
      });
      for (const [, feature] of parts.filter(([f]) => f === 2)) {
        const own = Object.fromEntries(fields(feature));
        const tags = packed(own[2] ?? []), is = {};
        for (let i = 0; i < tags.length; i += 2) is[keys[tags[i]]] = values[tags[i + 1]];
        const name = is["name:en"] ?? is.name;
        if (is.kind !== "country" || !name) continue;
        const [, dx, dy] = packed(own[4] ?? []);
        const unzig = (n) => (n % 2 ? -(n + 1) / 2 : n / 2);
        const px = unzig(dx) / extent, py = unzig(dy) / extent;
        // A name in a tile's margin belongs to the next tile.
        if (!(px >= 0 && px < 1 && py >= 0 && py < 1)) continue;
        const size = 2 ** z;
        found.push({
          type: "Feature",
          properties: { name, rank: is.population_rank ?? 0 },
          geometry: {
            type: "Point",
            coordinates: [
              ((x + px) / size) * 360 - 180,
              (Math.atan(Math.sinh(Math.PI * (1 - (2 * (y + py)) / size))) * 180) / Math.PI,
            ],
          },
        });
      }
    }
    return found;
  }

  // The low-detail world file has no names in its single whole-world tile, only from the next
  // level down. Below zoom 1 they are read from there and drawn as a layer of their own.
  async function nameCountries(look, source, colours) {
    const world = source.tiles ? null : source.files.find((f) => f.max_zoom >= 1 && f.max_zoom < 10);
    if (!world || source.schema !== "protomaps") return;
    try {
      const archive = new window.pmtiles.PMTiles(here(world.url));
      const tiles = await Promise.all(
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(async ([x, y]) => {
          const tile = await archive.getZxy(1, x, y);
          return tile ? countryPoints(new Uint8Array(tile.data), 1, x, y) : [];
        }),
      );
      look.sources.countries = { type: "geojson", data: { type: "FeatureCollection", features: tiles.flat() } };
      look.layers.push({
        id: "countries-far", type: "symbol", source: "countries", maxzoom: 1,
        layout: { "text-field": ["get", "name"], "text-font": [source.font], "text-size": 12, "text-max-width": 8, "symbol-sort-key": ["-", 0, ["get", "rank"]] },
        paint: { "text-color": colours.text, "text-halo-color": colours.bg, "text-halo-width": 1.5 },
      });
    } catch (e) {
      // The map still works without the names.
      console.warn("Country names could not be read", e);
    }
  }

  // `number` is shown in the pin when there are several.
  function pinElement(colours, name, number) {
    const el = document.createElement("div");
    el.className = "fx-map-pin";
    el.innerHTML = `<svg viewBox="-16 -45 32 46" width="32" height="46"><path d="M0 0C-4-10-15-17-15-29a15 15 0 1 1 30 0C15-17 4-10 0 0Z"/><circle cx="0" cy="-29" r="5.5"/><text x="0" y="-23.5" text-anchor="middle" font-size="17" font-weight="700"></text></svg><span></span>`;
    el.querySelector("path").style.cssText = `fill:${colours.accent};stroke:${colours.bg};stroke-width:2`;
    const dot = el.querySelector("circle"), digits = el.querySelector("text");
    dot.style.fill = digits.style.fill = colours.accentText;
    if (number) {
      dot.remove();
      digits.textContent = number;
    }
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
    await nameCountries(look, source, colours);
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
    // The pins, in their order: {lat, lon, name, marker}. Dragging one moves it.
    const pins = (options.pins || []).map((p) => ({ lat: p.lat, lon: p.lon, name: p.label }));

    // The marker's box includes the name; the point of the pin is what sits on the place.
    const aim = (marker) => marker.setOffset([marker.getElement().offsetWidth / 2 - 16, 0]);

    function draw() {
      pins.forEach((pin, i) => {
        pin.marker?.remove();
        const element = pinElement(colours, pin.name, pins.length > 1 ? i + 1 : 0);
        pin.marker = new maplibre.Marker({ element, anchor: "bottom", draggable: true })
          .setLngLat([pin.lon, pin.lat])
          .addTo(map);
        aim(pin.marker);
        pin.marker.on("dragend", () => {
          const at = pin.marker.getLngLat().wrap();
          pin.lat = at.lat;
          pin.lon = at.lng;
        });
      });
    }
    draw();

    return {
      // Another pin at a search result, with the map moved to show it (and the others).
      add(json, name) {
        const found = JSON.parse(json);
        pins.push({ lat: found.lat, lon: found.lon, name });
        draw();
        if (pins.length > 1) {
          const all = new maplibre.LngLatBounds();
          pins.forEach((p) => all.extend([p.lon, p.lat]));
          map.fitBounds(all, { padding: 80, maxZoom: 15.5, duration: 0 });
          return;
        }
        const b = found.bounds;
        if (b) {
          map.fitBounds([[b[2], b[0]], [b[3], b[1]]], { padding: 40, maxZoom: 15.5, duration: 0 });
        } else {
          map.jumpTo({ center: [found.lon, found.lat], zoom: 15 });
        }
        map.setCenter([found.lon, found.lat]);
      },
      remove(index) {
        pins[index]?.marker?.remove();
        pins.splice(index, 1);
        draw();
      },
      label(index, name) {
        const pin = pins[index];
        if (!pin) return;
        pin.name = name;
        const span = pin.marker.getElement().querySelector("span");
        span.textContent = name;
        aim(pin.marker);
      },
      async save() {
        if (!pins.length) throw new Error("Search for a place first, to put a pin on the map");
        const centre = map.getCenter();
        const view = {
          center_lat: centre.lat,
          center_lon: centre.wrap().lng,
          zoom: Math.max(0, map.getZoom() + Math.log2(size.width / shown())),
          pin_lat: pins[0].lat,
          pin_lon: pins[0].lon,
          width: size.width,
          height: size.height,
        };
        const id = await picture(maplibre, look, view, size.ratio);
        return JSON.stringify({ id, view, pins: pins.map((p) => ({ lat: p.lat, lon: p.lon })) });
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

  window.framesMap = { open, countryPoints };
})();
