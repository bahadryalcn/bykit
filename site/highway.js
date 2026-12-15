// A fixed camera height and a shared distance coordinate keep markings, lamps
// and bridge portals together when the reader reverses direction.
const journey = document.querySelector(".journey");
const motion = matchMedia("(prefers-reduced-motion: no-preference)");
const mix = (a, b, t) => a + (b - a) * t;
function smooth(a, b, value) {
  const t = Math.max(0, Math.min(1, (value - a) / (b - a)));
  return t * t * (3 - 2 * t);
}
function noise(i) {
  const n = Math.sin(i * 127.1 + 311.7) * 43758.5453;
  return n - Math.floor(n);
}

// Cache the falloff rather than blurring each lamp at full canvas resolution.
function glow(color) {
  const sprite = document.createElement("canvas");
  sprite.width = sprite.height = 96;
  const g = sprite.getContext("2d");
  const halo = g.createRadialGradient(48, 48, 0, 48, 48, 48);
  for (const [r, a] of [[0, 1], [.06, .7], [.2, .32], [.55, .08], [1, 0]]) {
    halo.addColorStop(r, `rgba(${color},${a})`);
  }
  g.fillStyle = halo;
  g.fillRect(0, 0, 96, 96);
  return sprite;
}

function renderer(ctx) {
  const red = glow("255, 27, 21");
  const pearl = glow("255, 207, 176");
  const particles = Array.from({ length: 320 }, (_, i) => ({
    x: noise(i), y: noise(i + 400), light: noise(i + 800), depth: noise(i + 1200),
  }));

  function light(sprite, x, y, rx, ry = rx) {
    ctx.drawImage(sprite, x - rx, y - ry, rx * 2, ry * 2);
  }
  function line(x, y, endX, endY, width, color) {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(endX, endY);
    ctx.stroke();
  }

  function skyline(width, horizon, center, distance, city) {
    const sky = ctx.createLinearGradient(0, 0, 0, horizon);
    sky.addColorStop(0, "#050507");
    sky.addColorStop(.5, "#10101a");
    sky.addColorStop(.8, "#331820");
    sky.addColorStop(1, "#de4232");
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, width, horizon + 1);
    light(red, center, horizon, width * .52, horizon * .59);
    for (const p of particles) {
      ctx.globalAlpha = p.light * .65;
      ctx.fillStyle = "#ffe6d8";
      ctx.fillRect(p.x * width, p.y * horizon * .82, 1, 1);
    }
    ctx.globalAlpha = 1;
    // Layered ridges silhouette the horizon. Nearby ridges have more parallax.
    for (let layer = 0; layer < 3; layer++) {
      ctx.fillStyle = ["#3a1822", "#1e1019", "#09090e"][layer];
      ctx.beginPath();
      ctx.moveTo(0, horizon);
      for (let x = 0; x <= width + 4; x += 4) {
        const u = (x - center) / horizon;
        const t = u + layer * 9 + distance * (.0004 + layer * .0008);
        const ridge = .16 + .08 * Math.sin(t * 4) + .045 * Math.sin(t * 11) +
          .022 * Math.sin(t * 26) + .009 * Math.sin(t * 93);
        ctx.lineTo(x, horizon - horizon * Math.min(1, Math.abs(u)) * ridge * (1.32 - .38 * layer));
      }
      ctx.lineTo(width, horizon);
      ctx.fill();
    }
    for (let i = 0; i < 90; i++) {
      const p = particles[i];
      const x = center + (p.x - .5) * width * 1.35;
      const h = horizon * (.012 + mix(.045, .23, city) * p.y ** 3);
      const w = 3 + p.light * horizon * .043;
      ctx.fillStyle = "#0b080d";
      ctx.fillRect(x, horizon - h, w, h + 1);
      ctx.fillStyle = p.light > .5 ? "#96615c" : "#464657";
      for (let j = 4; j < h; j += 5) ctx.fillRect(x + 1, horizon - j, w * .36, 1);
    }
    for (const p of particles) {
      const x = (p.x * width + center) % width;
      ctx.fillStyle = p.light > .75 ? "#ff9772" : "#802527";
      ctx.fillRect(x, horizon - 1 - p.y * 4, 1 + p.light, 1);
    }
  }

  function highway(width, height, distance) {
    // Anchor arches to the road so they approach from the horizon one by one.
    const cityStart = 270;
    const city = smooth(cityStart - 125, cityStart, distance);
    const horizon = height * .435;
    const focal = Math.min(width * .86, height * 1.04);
    const eye = 1.42;
    const curve = mix(.00235, .00072, city);
    const bend = Math.sin(distance / 38) * curve;
    // Perspective in metres. The camera follows the tangent to the bend.
    const point = z => {
      const k = focal / z;
      return {
        x: width / 2 + k * bend * z * z / (1 + z / 175),
        y: horizon + eye * k,
        k,
      };
    };
    const near = eye * focal / (height - horizon);
    const far = 360;
    const vanishing = point(far).x;
    skyline(width, horizon, vanishing, distance, city);

    const asphalt = ctx.createLinearGradient(0, horizon, 0, height);
    asphalt.addColorStop(0, "#36141a");
    asphalt.addColorStop(.18, "#16121a");
    asphalt.addColorStop(.72, "#0b0c12");
    asphalt.addColorStop(1, "#07070b");
    ctx.fillStyle = asphalt;
    ctx.fillRect(0, horizon, width, height - horizon);
    light(red, vanishing, horizon, width * .31, height * .056);
    // Draw each curved strip as a single path to avoid seams between slices.
    const slices = Array.from({ length: 76 }, (_, i) => point(far * (near / far) ** (i / 75)));
    function strip(side, offset, thickness, color) {
      ctx.beginPath();
      for (const p of slices) ctx.lineTo(p.x + side * offset * p.k, p.y);
      for (let i = slices.length - 1; i >= 0; i--) {
        const p = slices[i];
        ctx.lineTo(p.x + side * (offset + thickness) * p.k, p.y);
      }
      ctx.fillStyle = color;
      ctx.fill();
    }
    for (const side of [-1, 1]) {
      strip(side, 5.3, 100, "#07070b");
      strip(side, 3.55, 1.75, "#fc18200e");
      strip(side, 4.52, .72, "#ff232331");
      strip(side, 4.85, .26, "#ff18232e");
      strip(side, 4.92, .095, "#ff2b22");
      strip(side, 4.96, .028, "#ffd0a6");
      strip(side, 4.24, .045, "#bf6661");
      strip(side, 1.78, .052, "#eff0ff16");
    }
    // Fine broken reflections move at the same speed as the lane markers.
    for (const p of particles) {
      const z = near + ((p.y * 46 - distance % 46 + 46) % 46);
      const { x, y, k } = point(z);
      ctx.fillStyle = p.light > .6 ? "#c55c5426" : "#eff1ff11";
      ctx.fillRect(x + (p.x - .5) * 10 * k, y, Math.max(1, k * .045), 1);

      // Broken reflections of the distant lights on either side of the road.
      const drop = p.depth ** 3 * height * .22;
      const shore = (p.x * width + vanishing) % width;
      const road = point(eye * focal / Math.max(.001, drop));
      if (Math.abs(shore - road.x) > 5.4 * road.k) {
        ctx.fillStyle = p.light > .75 ? "#ff80544d" : "#bf434e30";
        ctx.fillRect(shore, horizon + drop, 1 + drop * .12, 1);
      }
    }
    // Far to near so every portal occludes the one behind it.
    const spacing = 9;
    for (let n = Math.floor((far + distance) / spacing); n * spacing - distance > .1; n--) {
      const portal = n * spacing >= cityStart;
      const z = n * spacing - distance;
      const { x, y, k } = point(z);
      const dash = point(Math.max(near, z - 3.7));
      ctx.globalAlpha = 1 - smooth(170, far, z);
      for (const sign of [-1, 1]) {
        if (z > near) {
          ctx.fillStyle = "#ded6d2";
          ctx.beginPath();
          ctx.moveTo(x + sign * 1.73 * k, y);
          ctx.lineTo(x + sign * 1.83 * k, y);
          ctx.lineTo(dash.x + sign * 1.83 * dash.k, dash.y);
          ctx.lineTo(dash.x + sign * 1.73 * dash.k, dash.y);
          ctx.fill();
        }
        const edge = x + sign * k * 5.25;
        if (edge < -k * 2 || edge > width + k * 2) continue;
        line(edge, y, edge, y - k * .92, Math.max(1, k * .09), "#3a2229");
        light(red, edge, y - k * .84, k * 1.6, k * 1.35);
        line(edge, y - k * .7, edge, y - k, Math.max(1, k * .065), "#ffc3a9");
        light(red, edge, y, k * .46, k * .1);
        if (!portal && n % 3 === 0) {
          const top = y - k * 5.5;
          line(edge, y, edge, top, Math.max(1, k * .09), "#100e15");
          line(edge, top, edge - sign * k * 1.2, top - .4 * k, k * .085, "#17121b");
          light(pearl, edge - sign * k * 1.2, top - .4 * k, k * .92);
          line(edge - sign * k * .95, top - .32 * k, edge - sign * k * 1.4, top - .46 * k, k * .07, "#fff7e0");
        }
      }
      if (portal && z > near) {
        const roof = y - 5.85 * k;
        ctx.beginPath();
        for (const side of [-1, 1]) {
          const x1 = x + side * k * 5.55;
          if (side === -1) ctx.moveTo(x1, y);
          else ctx.lineTo(x + side * k * 4.1, roof);
          ctx.lineTo(x1, roof + 1.45 * k);
          if (side === -1) ctx.lineTo(x + side * k * 4.1, roof);
          else ctx.lineTo(x1, y);
        }
        for (const [weight, color] of [[.48, "#110d14"], [.24, "#702027"], [.08, "#ff473f"], [.025, "#ffddd0"]]) {
          ctx.lineWidth = weight * k;
          ctx.strokeStyle = color;
          ctx.stroke();
        }
        light(red, x, roof, 5 * k, .65 * k);
      }
    }
    ctx.globalAlpha = 1;
  }

  function tunnel(width, height, y, t) {
    const radius = Math.hypot(width, height) * .54;
    const x = width / 2;
    ctx.globalAlpha = t;
    light(red, x, y, radius * .62, radius * .38);
    for (const p of particles) {
      const theta = p.x * Math.PI * 2 + t * .32;
      const d = (1 + p.y + t * 2) % 1;
      const r = (.09 + d ** 3) * radius;
      const length = r * (.05 + p.light * .35);
      const vx = Math.cos(theta);
      const vy = Math.sin(theta);
      ctx.globalAlpha = t * d * smooth(1, .84, d) * Math.abs(vy);
      line(x + r * vx, y + r * vy, x + (r + length) * vx, y + (r + length) * vy,
        .55 + d, p.light > .86 ? "#ffceb5" : "#eb2936");
    }
    ctx.globalAlpha = 1;
  }

  return (width, height, distance, flow, logoY) => {
    ctx.fillStyle = "#060608";
    ctx.fillRect(0, 0, width, height);
    if (flow < 1) highway(width, height, distance);
    if (flow > 0) {
      ctx.globalAlpha = flow;
      ctx.fillStyle = "#060608";
      ctx.fillRect(0, 0, width, height);
      tunnel(width, height, logoY, flow);
    }
  };
}

function drive(element) {
  const canvas = element.querySelector(".highway");
  const ctx = canvas.getContext("2d", { alpha: false });
  if (!ctx) return;
  const draw = renderer(ctx);
  const stage = canvas.parentElement;
  const logo = element.querySelector(".output-flow");
  let frame = 0;

  function update() {
    frame = 0;
    const box = element.getBoundingClientRect();
    if (box.bottom <= 0 || box.top >= innerHeight) return;
    const { clientWidth: width, clientHeight: height } = canvas;
    if (!width || !height) return;
    // Bound raster work on large and high-density screens.
    const ratio = Math.min(devicePixelRatio, 2, Math.sqrt(1_500_000 / (width * height)));
    const w = Math.round(width * ratio);
    const h = Math.round(height * ratio);
    // Opening an FAQ or the full results moves the finish, not the camera.
    const root = document.documentElement;
    const remaining = root.scrollHeight - root.clientHeight - window.scrollY;
    const flow = smooth(logo.offsetHeight, 1, remaining);
    const logoY = flow ? box.bottom - logo.offsetHeight / 2 - canvas.getBoundingClientRect().top : 0;
    const visibility = smooth(0, stage.clientHeight * .48, window.scrollY);
    logo.style.setProperty("--flow", flow);
    logo.style.setProperty("--pulse-x", `${mix(-34, 52, flow)}%`);
    stage.style.setProperty("--visibility", visibility);
    if (!visibility) return;
    if (w !== canvas.width || h !== canvas.height) {
      canvas.width = w;
      canvas.height = h;
      ctx.setTransform(w / width, 0, 0, h / height, 0, 0);
    }
    draw(width, height, 8 + window.scrollY * .085, flow, logoY);
  }

  function requestFrame() {
    if (!frame) frame = requestAnimationFrame(update);
  }
  // No continuous render loop. Stop listening outside the scene.
  const observer = new IntersectionObserver(entries => {
    const entry = entries[entries.length - 1];
    if (entry.isIntersecting) {
      window.addEventListener("scroll", requestFrame, { passive: true });
      requestFrame();
    } else window.removeEventListener("scroll", requestFrame);
  });
  const size = new ResizeObserver(requestFrame);
  function sync() {
    element.classList.toggle("is-driving", motion.matches);
    if (motion.matches) {
      observer.observe(element);
      size.observe(stage);
      size.observe(document.body);
      window.addEventListener("resize", requestFrame);
    } else {
      observer.disconnect();
      size.disconnect();
      window.removeEventListener("scroll", requestFrame);
      window.removeEventListener("resize", requestFrame);
      cancelAnimationFrame(frame);
      frame = 0;
      canvas.width = canvas.height = 0;
    }
  }
  motion.addEventListener?.("change", sync);
  sync();
}

if (journey && "IntersectionObserver" in window && "ResizeObserver" in window) drive(journey);
