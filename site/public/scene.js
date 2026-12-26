// The landscape behind the page, drawn dot by dot. `scene.show({ time, bars })` sets the
// hour (0 dusk, 1 night, 2 dawn) and how full the two bars on the sign are.
const scene = (() => {
  const canvas = document.getElementById('scene');
  const paper = canvas.getContext('2d', { alpha: false });
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // The colours of the three hours. `sky` from the top to the horizon.
  const hours = [
    {
      sky: ['#2a2058', '#352869', '#443080', '#573a90', '#713f97', '#94499a', '#c05e95', '#e67f86', '#ffb37c'],
      cloud: ['#e58f93', '#a4588f'],
      ridges: ['#7b5c9d', '#483d80', '#322b63'],
      bush: '#14122a', road: '#2b2249', line: '#8a6694', dark: 1, stars: .14
    },
    {
      sky: ['#090b20', '#0c0f2b', '#101437', '#151a44', '#1b2151', '#222a5f', '#2b356e', '#36427d', '#45528c'],
      cloud: ['#333c73', '#262d5c'],
      ridges: ['#2a3062', '#1d224c', '#141838'],
      bush: '#080917', road: '#14162f', line: '#50558a', dark: .72, stars: 1
    },
    {
      sky: ['#41589f', '#5673b3', '#7190c5', '#90abd2', '#b1c3da', '#cfd4da', '#e8dcd0', '#f8dfba', '#ffd896'],
      cloud: ['#fff0dc', '#c3cbdd'],
      ridges: ['#8496c2', '#566ea4', '#3a4f80'],
      bush: '#1b2547', road: '#3a4568', line: '#aab4d2', dark: 1.12, stars: 0
    }
  ];

  // The same landscape on every visit.
  const random = (seed) => () => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  };
  const wave = (seed, parts) => {
    const next = random(seed);
    const waves = parts.map(([length, height]) => [(2 * Math.PI) / length, height, next() * 7]);
    return (x) => waves.reduce((sum, [turn, height, start]) => sum + height * Math.sin(x * turn + start), 0);
  };
  const ridges = [
    { height: 54, step: 2, shape: wave(12, [[310, 8], [127, 5], [47, 2.5]]) },
    { height: 36, step: 2, shape: wave(35, [[260, 7], [97, 4], [41, 2]]) },
    { height: 19, step: 1, shape: wave(77, [[220, 5], [83, 3], [29, 1.5]]), hasTrees: true }
  ];
  // Where the bands of the sky begin: the bright ones are a narrow strip at the horizon.
  const bands = [0, .17, .33, .48, .61, .72, .81, .88, .94];
  const clouds = [[.05, .24, 1, 0], [.47, .12, .6, 1], [.7, .2, .8, 0], [.93, .29, 1, 1]];
  // Heaps of a cloud: from the left, how wide and how high; they stand on a flat ground.
  const heaps = [
    [[0, 12, 3], [6, 12, 7], [14, 16, 11], [26, 12, 8], [34, 16, 5], [46, 10, 2]],
    [[0, 10, 2], [6, 14, 5], [17, 10, 8], [24, 12, 5], [33, 9, 2]]
  ];

  let dot;
  let size;
  let state = { time: 0, bars: [.12, .38] };
  let shownTime;
  let frame = 0;
  let far;
  let near;
  const sprites = {};

  const mix = (a, b, share) => {
    const channel = (color, i) => parseInt(color.slice(1 + i * 2, 3 + i * 2), 16);
    return `rgb(${[0, 1, 2].map((i) => Math.round(channel(a, i) + (channel(b, i) - channel(a, i)) * share)).join(' ')})`;
  };
  // Between two hours in twelve steps, like the fades of old games.
  function colorsAt(time) {
    const from = hours[Math.min(1, Math.floor(time))];
    const to = hours[hours.indexOf(from) + 1];
    const share = Math.round((time - hours.indexOf(from)) * 12) / 12;
    const number = (key) => from[key] + (to[key] - from[key]) * share;
    return Object.fromEntries(Object.keys(from).map((key) => {
      if (typeof from[key] === 'number') return [key, number(key)];
      return [key, Array.isArray(from[key]) ? from[key].map((color, i) => mix(color, to[key][i], share)) : mix(from[key], to[key], share)];
    }));
  }

  function layer({ width, height } = size) {
    const made = document.createElement('canvas');
    made.width = width;
    made.height = height;
    const pen = made.getContext('2d');
    return { made, rect: (x, y, width, height, color) => { pen.fillStyle = color; pen.fillRect(x, y, width, height); }, pen };
  }

  function drawFar(colors) {
    const { made, rect } = layer();
    colors.sky.forEach((color, i) => {
      const top = Math.round(bands[i] * size.horizon);
      rect(0, top, size.width, size.height, color);
      if (!i) return;
      // Where two bands meet the upper one runs out in dots.
      for (const [row, gap, start] of [[-2, 4, 0], [-1, 2, 1], [0, 2, 0], [1, 4, 2]]) {
        for (let x = start; x < size.width; x += gap) rect(x, top + row, 1, 1, row < 0 ? color : colors.sky[i - 1]);
      }
    });
    return made;
  }

  // On a phone the page and the widget stand in front of the station, and the sign was behind
  // their letters. There it is higher or lower: next to the buttons of the page, or on top of
  // the widget, whichever is nearer.
  const hero = document.querySelector('.hero');
  const lastLine = hero.querySelector('small');
  const sign = { left: 104, width: 28, height: 17, neck: 24 };
  function liftOf(width, ground) {
    if (width > 180) return 0;
    const usual = ground - 64;
    const [line, widget] = [lastLine.offsetTop, hero.offsetTop + hero.offsetHeight].map((y) => Math.floor(y / dot) - sign.height - 2);
    if (usual <= line) return 0;
    return usual - (usual - line < widget - usual ? line : widget);
  }
  function withLift(station, lift) {
    if (!station || !lift) return station;
    const top = Math.max(0, lift);
    const { made, pen } = layer({ width: station.width, height: station.height + top });
    const { left, width, neck } = sign;
    pen.drawImage(station, 0, top);
    pen.clearRect(left, 0, width, top + neck);
    if (lift > 0) pen.drawImage(station, left, neck, width, 1, left, neck, width, lift);
    // The pole that is now above the sign.
    else pen.clearRect(left + 13, neck, 7, -lift);
    pen.drawImage(station, left, 0, width, neck, left, top - lift, width, neck);
    return made;
  }

  function drawNear(colors) {
    const { made, rect, pen } = layer();
    const next = random(5);
    ridges.forEach(({ height, step, shape, hasTrees }, i) => {
      for (let x = 0; x < size.width; x += 1) {
        // From the right end, where the station stands.
        const along = size.width - x;
        const rise = Math.round((height + shape(along)) / step) * step + (hasTrees && next() < .22 ? 1 + Math.round(next()) : 0);
        rect(x, size.ground - rise, 1, rise, colors.ridges[i]);
      }
    });
    const bushes = wave(9, [[61, 1.6], [23, 1.4]]);
    for (let x = 0; x < size.width; x += 1) {
      const rise = Math.max(2, Math.round(6 + bushes(x) + (next() < .25 ? 1.5 : 0)));
      rect(x, size.ground - rise, 1, rise, colors.bush);
    }
    const tint = (sprite, x, y, color) => {
      if (!sprite) return;
      // As large as the picture: on a narrow phone the station is wider than the page.
      const { made: tinted, pen: brush } = layer(sprite);
      brush.drawImage(sprite, 0, 0);
      if (color) {
        brush.globalCompositeOperation = 'source-in';
        brush.fillStyle = color;
        brush.fillRect(0, 0, sprite.width, sprite.height);
        pen.drawImage(tinted, 0, 0, sprite.width, sprite.height, x, y, sprite.width, sprite.height);
        return;
      }
      const picture = brush.getImageData(0, 0, sprite.width, sprite.height);
      for (let i = 0; i < picture.data.length; i += 4) {
        const [r, g, b] = picture.data.slice(i, i + 3);
        // Lamps stay as bright as they are.
        if (r > 200 && g > 110 && b < 140) continue;
        for (let c = 0; c < 3; c += 1) picture.data[i + c] = Math.min(255, [r, g, b][c] * colors.dark);
      }
      brush.putImageData(picture, 0, 0);
      pen.drawImage(tinted, 0, 0, sprite.width, sprite.height, x, y, sprite.width, sprite.height);
    };
    tint(sprites.pines, size.width > 260 ? 6 : -34, size.ground - 58, colors.bush);
    rect(0, size.ground, size.width, size.height, colors.road);
    rect(0, size.ground, size.width, 1, colors.line);
    for (let x = size.width % 22; x < size.width; x += 22) rect(x, size.ground + 7, 11, 1, colors.line);
    rect(0, size.ground + 14, size.width, size.height, colors.bush);
    for (let x = 0; x < size.width; x += 1) if (next() < .16) rect(x, size.ground + 13, 1 + Math.round(next()), 1, colors.bush);
    tint(withLift(sprites.station, size.lift), size.station, size.ground - 64 - Math.max(0, size.lift));
    // The light of the lamps on the road.
    for (const [row, inset, color] of [[1, 2, '#fdbc4d'], [2, 7, '#f59832'], [3, 15, '#db7b35'], [4, 28, '#b05a34']]) {
      for (let x = inset; x < 80 - inset; x += 1) if (next() < 1.05 - row * .14) rect(size.station + x, size.ground + row, 1, 1, color);
    }
    return made;
  }

  function draw() {
    const colors = colorsAt(state.time);
    if (shownTime !== colors.sky[0] + colors.sky[8]) {
      far = drawFar(colors);
      near = drawNear(colors);
      shownTime = colors.sky[0] + colors.sky[8];
    }
    const rect = (x, y, width, height, color) => { paper.fillStyle = color; paper.fillRect(x, y, width, height); };
    paper.drawImage(far, 0, 0);

    const next = random(31);
    const stars = Math.round((size.width * size.horizon) / 420);
    for (let i = 0; i < stars; i += 1) {
      const [x, y, turn] = [Math.floor(next() * size.width), Math.floor(next() ** 1.4 * size.horizon * .8), Math.floor(next() * 40)];
      // In the evening none between the letters of the page.
      if (i / stars > colors.stars || (colors.stars < .3 && x < size.width * .62)) continue;
      const isBright = (frame + turn) % 40 > 3;
      rect(x, y, 1, 1, isBright ? '#f6ecd8' : '#7d79b0');
      if (i % 13 === 0 && isBright) for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) rect(x + dx, y + dy, 1, 1, '#8f8bc4');
    }

    for (const [left, top, share, kind] of clouds) {
      const x = Math.floor((left * size.width + frame * .06 * share + 60) % (size.width + 120)) - 60;
      const y = Math.round(top * size.horizon);
      const [light, shade] = colors.cloud;
      for (const [start, width, height] of heaps[kind]) {
        rect(x + start + 1, y - height, width - 2, 1, light);
        rect(x + start, y - height + 1, width, height - 1, light);
      }
      for (const [start, width, height] of heaps[kind]) {
        rect(x + start + 2, y - Math.ceil(height * .35), width, Math.ceil(height * .35), shade);
      }
      rect(x - 3, y, heaps[kind].at(-1)[0] + 16, 1, shade);
    }

    paper.drawImage(near, 0, 0);

    // The sign shows the first two bars of the widget.
    const [purple, yellow] = [[109, '#c59dff', '#7c4dff'], [109, '#ffd34d', '#f09a00']];
    [purple, yellow].forEach(([left, light, full], i) => {
      const length = Math.round(17 * Math.min(1, state.bars[i]));
      if (!length) return;
      const top = size.ground - 64 - size.lift + 5 + i * 5;
      rect(size.station + left, top, length, 1, light);
      rect(size.station + left, top + 1, length, 2, full);
    });

    // Now and then a car.
    if (sprites.car && !isStill) {
      const x = ((frame * 2) % (size.width * 2.6 + 60)) - 30;
      if (x < size.width) {
        paper.drawImage(sprites.car, x, size.ground + 2);
        if (state.time > .4 && state.time < 1.6) for (let i = 0; i < 16; i += 2) rect(x + 27 + i, size.ground + 7 + (i % 4 ? 1 : 0), 1, 1, '#fdd977');
      }
    }
  }

  function measure() {
    dot = Math.max(1, Math.round((innerWidth < 720 ? 3 : 4) * devicePixelRatio)) / devicePixelRatio;
    const { clientWidth, clientHeight } = canvas.parentElement;
    const [width, height] = [Math.ceil(clientWidth / dot), Math.ceil(clientHeight / dot)];
    const ground = height - Math.round(44 / dot) - 18;
    size = { width, height, ground, horizon: ground - 42, station: width - (width > 180 ? 134 : 130), lift: liftOf(width, ground) };
    canvas.width = width;
    canvas.height = height;
    canvas.style.width = `${width * dot}px`;
    canvas.style.height = `${height * dot}px`;
    shownTime = undefined;
    draw();
  }

  const base = document.currentScript.src;
  for (const name of ['station', 'pines', 'car']) {
    const image = new Image();
    image.onload = () => { sprites[name] = image; shownTime = undefined; draw(); };
    image.src = new URL(`scene/${name}.png`, base);
  }
  measure();
  addEventListener('resize', measure);
  // The lines above the widget are as high as their letters.
  document.fonts.ready.then(measure);
  if (!isStill) {
    let isSeen = true;
    new IntersectionObserver(([entry]) => { isSeen = entry.isIntersecting; }).observe(canvas);
    setInterval(() => {
      if (!isSeen || document.hidden) return;
      frame += 1;
      draw();
    }, 100);
  }

  return { show(next) { state = { ...state, ...next }; draw(); } };
})();
