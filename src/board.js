const Board = (() => {
  const CELL = 60;
  const MARGIN = 40;
  const RED_NAMES = ['', '帥', '仕', '相', '傌', '俥', '炮', '兵'];
  const BLACK_NAMES = ['', '將', '士', '象', '馬', '車', '砲', '卒'];
  const START = [
    -5, -4, -3, -2, -1, -2, -3, -4, -5,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, -6, 0, 0, 0, 0, 0, -6, 0,
    -7, 0, -7, 0, -7, 0, -7, 0, -7,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
    7, 0, 7, 0, 7, 0, 7, 0, 7,
    0, 6, 0, 0, 0, 0, 0, 6, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0,
    5, 4, 3, 2, 1, 2, 3, 4, 5,
  ];

  const x = (c) => MARGIN + c * CELL;
  const y = (r) => MARGIN + r * CELL;

  function display(square, flipped) {
    const r = Math.floor(square / 9);
    const c = square % 9;
    return flipped ? [9 - r, 8 - c] : [r, c];
  }

  function grid() {
    const parts = [`<rect class="board-bg" x="${MARGIN - 24}" y="${MARGIN - 24}" width="${8 * CELL + 48}" height="${9 * CELL + 48}" rx="10"/>`];
    parts.push(`<rect class="line frame" x="${MARGIN - 6}" y="${MARGIN - 6}" width="${8 * CELL + 12}" height="${9 * CELL + 12}"/>`);
    for (let r = 0; r < 10; r += 1) {
      parts.push(`<line class="line" x1="${x(0)}" y1="${y(r)}" x2="${x(8)}" y2="${y(r)}"/>`);
    }
    for (let c = 0; c < 9; c += 1) {
      if (c === 0 || c === 8) {
        parts.push(`<line class="line" x1="${x(c)}" y1="${y(0)}" x2="${x(c)}" y2="${y(9)}"/>`);
      } else {
        parts.push(`<line class="line" x1="${x(c)}" y1="${y(0)}" x2="${x(c)}" y2="${y(4)}"/>`);
        parts.push(`<line class="line" x1="${x(c)}" y1="${y(5)}" x2="${x(c)}" y2="${y(9)}"/>`);
      }
    }
    for (const [top, bottom] of [[0, 2], [7, 9]]) {
      parts.push(`<line class="line" x1="${x(3)}" y1="${y(top)}" x2="${x(5)}" y2="${y(bottom)}"/>`);
      parts.push(`<line class="line" x1="${x(5)}" y1="${y(top)}" x2="${x(3)}" y2="${y(bottom)}"/>`);
    }
    const riverY = y(4.5);
    parts.push(`<text class="river" x="${x(2)}" y="${riverY}">楚　河</text>`);
    parts.push(`<text class="river" x="${x(6)}" y="${riverY}">漢　界</text>`);
    return parts.join('');
  }

  const GRID = grid();

  function render(svg, opts) {
    const board = opts.board || START;
    const flipped = !!opts.flipped;
    const parts = [GRID];

    if (opts.lastMove) {
      for (const square of opts.lastMove) {
        const [r, c] = display(square, flipped);
        parts.push(`<rect class="last" x="${x(c) - 29}" y="${y(r) - 29}" width="58" height="58" rx="8"/>`);
      }
    }

    for (const square of opts.ghosts || []) {
      const piece = START[square];
      const [r, c] = display(square, flipped);
      const red = piece > 0;
      const name = (red ? RED_NAMES : BLACK_NAMES)[Math.abs(piece)];
      parts.push(
        `<g class="piece ghost ${red ? 'red' : 'black'}" transform="translate(${x(c)} ${y(r)})">` +
          '<circle class="disc" r="26"/><circle class="ring" r="21.5"/>' +
          `<text dy="0.36em">${name}</text></g>`,
      );
    }

    board.forEach((piece, square) => {
      if (!piece) return;
      const [r, c] = display(square, flipped);
      const red = piece > 0;
      const name = (red ? RED_NAMES : BLACK_NAMES)[Math.abs(piece)];
      const classes = ['piece', red ? 'red' : 'black'];
      if (square === opts.selected) classes.push('selected');
      if (square === opts.checkSquare) classes.push('checked');
      parts.push(
        `<g class="${classes.join(' ')}" transform="translate(${x(c)} ${y(r)})">` +
          '<circle class="disc" r="26"/><circle class="ring" r="21.5"/>' +
          `<text dy="0.36em">${name}</text></g>`,
      );
    });

    for (const square of opts.targets || []) {
      const [r, c] = display(square, flipped);
      if (board[square]) {
        parts.push(`<circle class="target capture" cx="${x(c)}" cy="${y(r)}" r="29"/>`);
      } else {
        parts.push(`<circle class="target" cx="${x(c)}" cy="${y(r)}" r="8"/>`);
      }
    }

    svg.innerHTML = parts.join('');
  }

  function squareAt(svg, event, flipped) {
    const point = svg.createSVGPoint();
    point.x = event.clientX;
    point.y = event.clientY;
    const local = point.matrixTransform(svg.getScreenCTM().inverse());
    const c = Math.round((local.x - MARGIN) / CELL);
    const r = Math.round((local.y - MARGIN) / CELL);
    if (r < 0 || r > 9 || c < 0 || c > 8) return null;
    const near = Math.hypot(local.x - x(c), local.y - y(r)) <= CELL * 0.5;
    if (!near) return null;
    return flipped ? (9 - r) * 9 + (8 - c) : r * 9 + c;
  }

  return { render, squareAt, START };
})();
