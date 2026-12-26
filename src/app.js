const $ = (id) => document.getElementById(id);

const state = {
  users: [],
  session: null,
  game: null,
  selected: null,
  pendingAi: new Set(),
  unlockUser: null,
  resignArmed: false,
  deleteArmed: null,
  line: null,
  replay: null,
  setup: null,
};

const RESULT_TEXT = { win: '勝', loss: '負', draw: '和' };
const DRAW_LABELS = ['不和', '略求勝', '中立', '願和', '想和'];
const DELETED = { id: '', name: '（已刪除）', title: '', quote: '', blurb: '', calc: 0, blunder: 0, attack: 0, defense: 0, draw: 0, custom: true };

function opponents() {
  return state.session ? state.session.opponents : [];
}

function persona(id) {
  return opponents().find((p) => p.id === id) || { ...DELETED, id };
}

function tally(id) {
  const t = state.session && state.session.tallies.find((x) => x.opponent_id === id);
  return t || { wins: 0, losses: 0, draws: 0 };
}

function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key === 'class') node.className = value;
    else if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  for (const child of children) {
    if (child == null) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

function show(view) {
  $('login-view').hidden = view !== 'login';
  $('game-view').hidden = view !== 'game';
}

async function boot() {
  try {
    const data = await API.bootstrap();
    state.users = data.users;
    if (data.user) {
      await enterGame();
    } else {
      showLogin();
    }
  } catch (error) {
    toast(error);
    showLogin();
  }
}

function showLogin() {
  state.unlockUser = null;
  $('unlock-form').hidden = true;
  $('user-list').replaceChildren(
    ...state.users.map((user) =>
      el('li', {},
        el('button', { class: 'user', type: 'button', onclick: () => pickUser(user) },
          el('span', { class: 'user-name' }, user.name, user.has_password ? el('span', { class: 'lock', title: '有密碼' }, ' 🔒') : null),
          el('small', { class: 'muted' }, `${user.wins} 勝 ${user.losses} 負 ${user.draws} 和`),
        ),
      ),
    ),
  );
  $('no-users').hidden = state.users.length > 0;
  show('login');
}

async function pickUser(user) {
  if (!user.has_password) {
    await login(user.id, null);
    return;
  }
  state.unlockUser = user;
  $('unlock-label').textContent = `「${user.name}」的密碼`;
  $('unlock-error').textContent = '';
  $('unlock-password').value = '';
  $('unlock-form').hidden = false;
  $('unlock-password').focus();
}

async function login(userId, password) {
  try {
    await API.login(userId, password);
    await enterGame();
  } catch (error) {
    $('unlock-error').textContent = String(error);
  }
}

$('unlock-form').addEventListener('submit', (event) => {
  event.preventDefault();
  if (state.unlockUser) login(state.unlockUser.id, $('unlock-password').value);
});

$('unlock-cancel').addEventListener('click', () => {
  state.unlockUser = null;
  $('unlock-form').hidden = true;
});

$('create-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  try {
    await API.createUser(form.name.value, form.password.value);
    form.reset();
    $('create-error').textContent = '';
    await enterGame();
  } catch (error) {
    $('create-error').textContent = String(error);
  }
});

$('to-login').addEventListener('click', async () => {
  await API.logout();
  const data = await API.bootstrap();
  state.users = data.users;
  state.session = null;
  state.game = null;
  leaveReplay();
  setMenu(false);
  showLogin();
});

function applySession(session) {
  state.session = session;
  state.game = session.game;
  state.selected = null;
  state.resignArmed = false;
  leaveReplay();
  state.line = null;
  state.setup = null;
}

async function enterGame() {
  applySession(await API.session());
  $('me-name').textContent = state.session.user.name;
  $('custom-card').hidden = true;
  show('game');
  render();
  maybeAi();
}

function currentId() {
  return state.session ? state.session.opponent_id : null;
}

function seatMode() {
  return !!(state.session && state.session.seat);
}

function seatName() {
  if (seatMode()) return persona(state.session.seat).name;
  return state.session ? state.session.user.name : '';
}

function thinking() {
  return !!state.game && state.pendingAi.has(state.game.id);
}

function playable() {
  const game = state.game;
  return !state.replay && game && !game.finished && !game.ai_turn && !thinking();
}

function canRestart() {
  const game = state.game;
  return !game || game.finished || (!thinking() && playerMoveCount(game) === 0);
}

const PIECE_NAMES = { 2: '士', 3: '象', 4: '馬', 5: '車', 6: '炮', 7: '兵' };
const COUNT_WORDS = ['', '單', '雙', '三', '四', '五'];

function handicapLabel(squares) {
  const counts = {};
  for (const s of squares) {
    const kind = Math.abs(Board.START[s]);
    counts[kind] = (counts[kind] || 0) + 1;
  }
  return [5, 6, 4, 2, 3, 7].filter((k) => counts[k]).map((k) => `${COUNT_WORDS[counts[k]] || counts[k]}${PIECE_NAMES[k]}`).join('、');
}

function handicapGiver(squares) {
  return squares.length ? Math.sign(Board.START[squares[0]]) : 0;
}

function handicapText(squares, playerColor, oursName, theirsName) {
  if (!squares || !squares.length) return '';
  const giver = handicapGiver(squares) === playerColor ? oursName : theirsName;
  return `讓子：${giver}讓${handicapLabel(squares)}`;
}

function setupGiverColor() {
  const s = state.setup;
  return s.giver === 'ours' ? s.color : -s.color;
}

function openSetup() {
  state.setup = { color: 1, giver: 'ours', squares: [], rating: 0 };
  render();
}

function updateSetup(change) {
  const s = state.setup;
  const resetsSquares = ('color' in change && change.color !== s.color) || ('giver' in change && change.giver !== s.giver);
  Object.assign(s, change);
  if (resetsSquares) {
    s.squares = [];
    s.rating = 0;
  }
  render();
}

async function toggleHandicap(square) {
  const s = state.setup;
  const piece = Board.START[square];
  if (!piece || Math.abs(piece) === 1 || Math.sign(piece) !== setupGiverColor()) return;
  s.squares = s.squares.includes(square) ? s.squares.filter((q) => q !== square) : [...s.squares, square];
  try {
    s.rating = (await API.handicapQuote(s.squares)).rating;
  } catch (error) {
    toast(error);
  }
  render();
}

function playerMoveCount(game) {
  const first = game.player_color === 1 ? 0 : 1;
  return Math.floor((game.moves.length + 1 - first) / 2);
}

function markOngoing(view) {
  const list = state.session.ongoing.filter((id) => id !== view.opponent_id);
  if (!view.finished && view.moves.length > 0) list.push(view.opponent_id);
  state.session.ongoing = list;
}

function accept(view) {
  markOngoing(view);
  if (!state.game || view.id !== state.game.id) return false;
  state.game = view;
  if (view.line) state.line = view.line;
  return true;
}

async function refreshRecord() {
  const fresh = await API.session();
  state.session.tallies = fresh.tallies;
  state.session.recent = fresh.recent;
  state.session.ongoing = fresh.ongoing;
  render();
}

function legalTargets(from) {
  if (!state.game) return [];
  return state.game.legal.filter(([f]) => f === from).map(([, t]) => t);
}

$('board').addEventListener('click', async (event) => {
  if (state.setup) {
    const square = Board.squareAt($('board'), event, state.setup.color === -1);
    if (square != null) toggleHandicap(square);
    return;
  }
  if (!playable()) return;
  const game = state.game;
  const square = Board.squareAt($('board'), event, game.player_color === -1);
  if (square == null) return;

  if (state.selected != null && legalTargets(state.selected).includes(square)) {
    const from = state.selected;
    state.selected = null;
    try {
      accept(await API.playMove(from, square));
    } catch (error) {
      toast(error);
    }
    render();
    afterMove(true);
    return;
  }

  const piece = game.board[square];
  const own = piece !== 0 && Math.sign(piece) === game.player_color;
  state.selected = own && state.selected !== square ? square : null;
  renderBoard();
});

function afterMove(byHand = false) {
  if (!state.game) return;
  if (state.game.finished) {
    refreshRecord();
  } else {
    maybeAi(byHand);
  }
}

function maybeAi(byHand = false) {
  const game = state.game;
  if (seatMode() && !byHand) return;
  if (game && game.ai_turn && !game.finished && !state.pendingAi.has(game.id)) aiTurn(game.id);
}

function step() {
  const game = state.game;
  if (!game || game.finished || state.pendingAi.has(game.id)) return;
  aiTurn(game.id, !game.ai_turn);
}

async function aiTurn(gameId, forSeat = false) {
  state.pendingAi.add(gameId);
  render();
  let shown = false;
  try {
    shown = accept(await (forSeat ? API.seatMove() : API.aiMove()));
  } catch (error) {
    if (state.game && state.game.id === gameId) toast(error);
  }
  state.pendingAi.delete(gameId);
  render();
  if (shown) afterMove();
  else renderSidebar();
}

async function startGame(color, handicap = []) {
  try {
    state.line = null;
    state.setup = null;
    state.game = await API.startGame(currentId(), color, handicap);
    accept(state.game);
    state.selected = null;
    state.resignArmed = false;
    render();
    afterMove();
  } catch (error) {
    toast(error);
  }
}

async function resign() {
  if (!state.resignArmed) {
    state.resignArmed = true;
    renderActions();
    setTimeout(() => { state.resignArmed = false; renderActions(); }, 3000);
    return;
  }
  state.resignArmed = false;
  try {
    accept(await API.resign());
    state.selected = null;
    render();
    refreshRecord();
  } catch (error) {
    toast(error);
  }
}

async function undoMove() {
  if (!state.game || !state.game.can_undo || thinking()) return;
  try {
    accept(await API.undoMove());
    state.selected = null;
    render();
  } catch (error) {
    toast(error);
  }
}

function setMenu(which) {
  const opponent = which === 'opponent';
  const account = which === 'account';
  const chronicle = which === 'chronicle';
  const annals = which === 'annals';
  const review = which === 'review';
  $('opponent-menu').hidden = !opponent;
  $('account-menu').hidden = !account;
  $('chronicle').hidden = !chronicle;
  $('annals').hidden = !annals;
  $('review').hidden = !review;
  $('menu-backdrop').hidden = !(opponent || account || chronicle || annals || review);
  $('open-annals').setAttribute('aria-expanded', String(annals));
  $('open-review').setAttribute('aria-expanded', String(review));
  $('open-menu').setAttribute('aria-expanded', String(opponent));
  $('open-account').setAttribute('aria-expanded', String(account));
  $('open-chronicle').setAttribute('aria-expanded', String(chronicle));
}

$('open-chronicle').addEventListener('click', async () => {
  if (!$('chronicle').hidden) {
    setMenu(false);
    return;
  }
  try {
    renderChronicle(await API.chronicle());
    setMenu('chronicle');
  } catch (error) {
    toast(error);
  }
});
$('close-chronicle').addEventListener('click', () => setMenu(false));
$('open-annals').addEventListener('click', async () => {
  if (!$('annals').hidden) {
    setMenu(false);
    return;
  }
  try {
    renderAnnals(await API.gameScores());
    setMenu('annals');
  } catch (error) {
    toast(error);
  }
});
$('close-annals').addEventListener('click', () => setMenu(false));
$('close-review').addEventListener('click', () => setMenu(false));
$('open-review').addEventListener('click', async () => {
  try {
    renderReview(await API.gameList());
    setMenu('review');
  } catch (error) {
    toast(error);
  }
});

function gameLine(g) {
  const who = g.seat ? `${persona(g.seat).name}出陣 對 ` : '';
  const parts = [`${who}${persona(g.opponent_id).name}`, g.player_color === 1 ? '執紅' : '執黑', `${g.plies} 步`];
  if (g.handicap && g.handicap.length) parts.push(handicapText(g.handicap, g.player_color, g.seat ? persona(g.seat).name : state.session.user.name, persona(g.opponent_id).name));
  if (g.undo_count) parts.push(`悔棋 ${g.undo_count} 次`);
  return parts.join(' · ');
}

const FIRST_ROWS = 200;

function fillLongList(node, items, make, empty) {
  const box = node.closest('.chronicle-scroll');
  const grow = (count) => {
    const from = node.children.length;
    node.append(...items.slice(from, from + count).map((item, i) => make(item, from + i)));
  };
  const before = node.children.length;
  node.replaceChildren();
  if (items.length) grow(Math.max(FIRST_ROWS, before));
  else node.append(empty);
  box.onscroll = () => {
    if (node.children.length < items.length && box.scrollTop + box.clientHeight * 2 > box.scrollHeight) grow(node.children.length);
  };
}

function renderReview(list) {
  const ongoingItem = (g) => el('li', { class: 'review-item' },
    el('span', { class: 'review-text' }, gameLine(g), el('small', { class: 'muted' }, ` ${g.started_at.slice(5, 16)} 開局`)),
    el('button', { class: 'mini primary', type: 'button', onclick: () => resumeGame(g.id) }, '回到棋局'),
  );
  const doneItem = (g) => el('li', { class: 'review-item' },
    el('span', { class: `badge ${g.result}` }, RESULT_TEXT[g.result]),
    el('span', { class: 'review-text' }, `${gameLine(g)} · ${g.reason}`,
      g.delta != null ? el('span', { class: `delta ${g.delta >= 0 ? 'up' : 'down'}` }, ` ${g.delta >= 0 ? '+' : '−'}${Math.abs(g.delta)}`) : null,
      g.unranked ? el('span', { class: 'unranked' }, ` 不計總分（${g.unranked}）`) : null,
      el('small', { class: 'muted' }, ` ${(g.ended_at || '').slice(5, 16)}`),
    ),
    el('button', { class: 'mini', type: 'button', onclick: () => { setMenu(false); openReplay(g.id); } }, '重看'),
  );
  const fill = (id, items, make, empty) => $(id).replaceChildren(...(items.length ? items.map(make) : [el('li', { class: 'review-empty' }, empty)]));
  fill('review-branch', list.ongoing.filter((g) => !g.ranked), ongoingItem, '沒有進行中的覆局。');
  fill('review-ongoing', list.ongoing.filter((g) => g.ranked), ongoingItem, '沒有沒下完的棋。');
  fillLongList($('review-done'), list.finished, doneItem, el('li', { class: 'review-empty' }, '還沒有下完的棋。'));
}

async function resumeGame(gameId) {
  setMenu(false);
  try {
    applySession(await API.resumeGame(gameId));
    render();
    maybeAi();
  } catch (error) {
    toast(error);
  }
}

function renderAnnals(scores) {
  const me = state.session ? state.session.user.id : null;
  const row = (g, index) => {
    const who = g.seat_name ? `${g.seat_name}出陣（${g.user_name}）` : g.user_name;
    const detail = [g.player_color === 1 ? '執紅' : '執黑', g.reason];
    if (g.hand_share != null) detail.push(`親手 ${Math.round(g.hand_share * 100)}%`);
    if (g.kind !== '一般') detail.push(`${g.kind}，不計總分`);
    detail.push((g.ended_at || '').slice(0, 16));
    return el('tr', { class: g.user_id === me ? 'mine' : '' },
      el('td', { class: 'num' }, index + 1),
      el('td', {},
        el('b', {}, who), ` 對 ${g.opponent_name}`,
        el('div', { class: 'muted small' }, detail.join(' · ')),
      ),
      el('td', {}, el('span', { class: `badge ${g.result}` }, RESULT_TEXT[g.result])),
      el('td', { class: `num rating delta ${g.score >= 0 ? 'up' : 'down'}` }, `${g.score >= 0 ? '+' : '−'}${Math.abs(g.score)}`),
    );
  };
  fillLongList($('annals-body'), scores, row, el('tr', {}, el('td', { colspan: 4, class: 'muted' }, '還沒有下完的棋。')));
}

function renderChronicle(entries) {
  const me = state.session ? `user:${state.session.user.id}` : null;
  const seat = state.session ? state.session.seat : null;
  const rows = entries.map((entry, index) => {
    const mine = entry.id === me || entry.id === seat;
    const games = entry.wins + entry.losses + entry.draws;
    return el('tr', { class: mine ? 'mine' : '' },
      el('td', { class: 'num' }, index + 1),
      el('td', {},
        el('b', {}, entry.name),
        el('span', { class: `tag ${entry.account ? 'account' : 'figure'}` }, entry.account ? '棋手' : '人物'),
        games === 0 ? el('small', { class: 'muted' }, ' 未出戰') : null,
      ),
      el('td', { class: 'num rating' }, entry.rating),
      el('td', { class: 'num' }, entry.wins),
      el('td', { class: 'num' }, entry.losses),
      el('td', { class: 'num' }, entry.draws),
    );
  });
  $('chronicle-body').replaceChildren(...rows);
}

$('open-menu').addEventListener('click', () => {
  setMenu($('opponent-menu').hidden ? 'opponent' : null);
  renderSidebar();
});
$('close-menu').addEventListener('click', () => setMenu(false));
$('close-account').addEventListener('click', () => setMenu(false));
$('open-account').addEventListener('click', async () => {
  if (!$('account-menu').hidden) {
    setMenu(false);
    return;
  }
  try {
    state.users = (await API.bootstrap()).users;
  } catch (error) {
    toast(error);
  }
  state.accountUnlock = null;
  renderAccount();
  setSeatPanel(false);
  setMenu('account');
});

function renderAccount() {
  const me = state.session ? state.session.user.id : null;
  $('account-list').replaceChildren(...state.users.map((user) =>
    el('li', {},
      el('button', { class: `pick ${user.id === me ? 'chosen' : ''}`, type: 'button', onclick: () => switchAccount(user) },
        el('span', { class: 'pick-text' },
          el('span', {}, el('b', {}, user.name), user.has_password ? ' 🔒' : '', user.id === me ? el('span', { class: 'tag' }, '目前') : null),
          el('small', { class: 'pick-stats muted' }, `${user.wins}勝 ${user.losses}負 ${user.draws}和`),
        ),
      ),
    ),
  ));
  const seat = state.session ? state.session.seat : null;
  const seatItem = (id, name, detail) => el('li', {},
    el('button', { class: `pick ${seat === id ? 'chosen' : ''}`, type: 'button', onclick: () => chooseSeat(id) },
      id ? seal(persona(id), 'small-seal') : null,
      el('span', { class: 'pick-text' }, el('b', {}, name), el('small', { class: 'pick-stats muted' }, detail)),
    ),
  );
  $('seat-list').replaceChildren(
    seatItem(null, '親自出陣', `${state.session ? state.session.user.name : ''}親自在棋盤上走子`),
    ...opponents().map((p) => seatItem(p.id, `${p.name}出陣`, `算${p.calc} 穩${5 - p.blunder} · 攻${p.attack} 守${p.defense}`)),
  );
  $('seat-current').textContent = `（${seat ? `${persona(seat).name}出陣` : '親自出陣'}）`;
  const unlock = state.accountUnlock;
  $('account-unlock').hidden = !unlock;
  if (unlock) $('account-unlock-label').textContent = `「${unlock.name}」的密碼`;
}

async function switchAccount(user, password = null) {
  if (state.session && user.id === state.session.user.id) {
    setMenu(false);
    return;
  }
  if (user.has_password && password === null) {
    state.accountUnlock = user;
    renderAccount();
    $('account-error').textContent = '';
    $('account-password').value = '';
    $('account-password').focus();
    return;
  }
  try {
    await API.login(user.id, password);
    state.accountUnlock = null;
    setMenu(false);
    await enterGame();
  } catch (error) {
    $('account-error').textContent = String(error);
  }
}

$('account-unlock').addEventListener('submit', (event) => {
  event.preventDefault();
  if (state.accountUnlock) switchAccount(state.accountUnlock, $('account-password').value);
});

$('account-unlock-cancel').addEventListener('click', () => {
  state.accountUnlock = null;
  renderAccount();
});

function setSeatPanel(open) {
  $('seat-panel').hidden = !open;
  $('toggle-seats').setAttribute('aria-expanded', String(open));
}

$('toggle-seats').addEventListener('click', () => {
  setSeatPanel($('seat-panel').hidden);
  if (!$('seat-panel').hidden) $('seat-panel').scrollIntoView({ block: 'nearest' });
});

async function chooseSeat(id) {
  setSeatPanel(false);
  setMenu(false);
  if (state.session && state.session.seat === id) return;
  try {
    applySession(await API.selectSeat(id));
    render();
    maybeAi();
  } catch (error) {
    toast(error);
  }
}
$('menu-backdrop').addEventListener('click', () => setMenu(false));
document.addEventListener('keydown', (event) => { if (event.key === 'Escape') setMenu(false); });

async function chooseOpponent(id) {
  setMenu(false);
  if (id === currentId() && !state.replay) return;
  try {
    applySession(await API.selectOpponent(id));
    state.deleteArmed = null;
    render();
    maybeAi();
  } catch (error) {
    toast(error);
  }
}

async function deleteOpponent(id) {
  if (state.deleteArmed !== id) {
    state.deleteArmed = id;
    renderSidebar();
    setTimeout(() => { if (state.deleteArmed === id) { state.deleteArmed = null; renderSidebar(); } }, 3000);
    return;
  }
  try {
    await API.deleteOpponent(id);
    state.deleteArmed = null;
    applySession(await API.session());
    render();
  } catch (error) {
    toast(error);
  }
}

async function openReplay(gameId) {
  try {
    const view = await API.gameReplay(gameId);
    state.setup = null;
    leaveReplay();
    state.replay = { view, step: 0, speed: 1000, timer: null };
    state.selected = null;
    render();
  } catch (error) {
    toast(error);
  }
}

const REPLAY_SPEEDS = [['慢', 2000], ['中', 1000], ['快', 400]];

function stopAutoplay() {
  if (state.replay && state.replay.timer) {
    clearInterval(state.replay.timer);
    state.replay.timer = null;
  }
}

function startAutoplay() {
  const r = state.replay;
  stopAutoplay();
  if (r.step >= r.view.moves.length) r.step = 0;
  r.timer = setInterval(() => {
    if (!state.replay || state.replay !== r) return;
    if (r.step >= r.view.moves.length) {
      stopAutoplay();
      render();
      return;
    }
    r.step += 1;
    render();
  }, r.speed);
  render();
}

function setReplaySpeed(ms) {
  const r = state.replay;
  r.speed = ms;
  if (r.timer) startAutoplay();
  else render();
}

function leaveReplay() {
  stopAutoplay();
  state.replay = null;
}

function replayStep(step) {
  const r = state.replay;
  stopAutoplay();
  r.step = Math.max(0, Math.min(r.view.moves.length, step));
  render();
}

async function branchHere() {
  const r = state.replay;
  try {
    applySession(await API.branchFrom(r.view.id, r.step));
    render();
    maybeAi();
  } catch (error) {
    toast(error);
  }
}

function render() {
  renderSidebar();
  renderHero();
  renderBoard();
  renderStatus();
  renderActions();
  renderMoves();
  renderRecord();
}

function renderBoard() {
  const s = state.setup;
  if (s) {
    const board = Board.START.map((p, sq) => (s.squares.includes(sq) ? 0 : p));
    Board.render($('board'), { board, flipped: s.color === -1, ghosts: s.squares });
    $('board').classList.remove('waiting');
    $('board').classList.add('setup');
    return;
  }
  $('board').classList.remove('setup');
  const r = state.replay;
  if (r) {
    const move = r.step > 0 ? r.view.moves[r.step - 1] : null;
    Board.render($('board'), {
      board: r.view.boards[r.step],
      flipped: r.view.player_color === -1,
      lastMove: move ? [move.from, move.to] : null,
    });
    $('board').classList.add('waiting');
    return;
  }
  const game = state.game;
  const last = game && game.moves.length ? game.moves[game.moves.length - 1] : null;
  Board.render($('board'), {
    board: game ? game.board : null,
    flipped: game ? game.player_color === -1 : false,
    selected: state.selected,
    targets: state.selected != null ? legalTargets(state.selected) : [],
    lastMove: last ? [last.from, last.to] : null,
    checkSquare: game ? game.check_square : null,
  });
  $('board').classList.toggle('waiting', !playable());
}

function meter(label, value, max = 5, text = value) {
  const bar = el('span', { class: 'meter-bar' });
  bar.style.setProperty('--value', String(value / max));
  return el('div', { class: 'meter' }, el('span', { class: 'meter-label' }, label), bar, el('span', { class: 'meter-value' }, text));
}

function seal(hero, extra = '') {
  const beaten = hero.id && tally(hero.id).wins > 0;
  return el('span', { class: `hero-seal ${beaten ? 'beaten' : ''} ${extra}`, title: beaten ? '已經贏過' : '還沒贏過' },
    (hero.name || '？').slice(0, 1),
    beaten ? el('span', { class: 'stamp' }, '勝') : null,
  );
}

function currentHero() {
  return persona(state.replay ? state.replay.view.opponent_id : currentId());
}

function renderSidebar() {
  if (!state.session) return;
  $('menu-current').textContent = persona(currentId()).name;
  $('me-name').textContent = state.session.user.name + (seatMode() ? `（${seatName()}出陣）` : '');
  if ($('opponent-menu').hidden) return;
  const ongoing = new Set(state.session.ongoing);
  const items = opponents().map((hero) => {
    const t = tally(hero.id);
    const chosen = hero.id === currentId() && !state.replay;
    const tags = [];
    if (ongoing.has(hero.id)) tags.push(el('span', { class: 'tag' }, '對局中'));
    const del = hero.custom
      ? el('button', {
        class: `mini ${state.deleteArmed === hero.id ? 'danger' : ''}`,
        type: 'button',
        title: '刪除這位自創對手',
        onclick: (event) => { event.stopPropagation(); deleteOpponent(hero.id); },
      }, state.deleteArmed === hero.id ? '確定？' : '刪除')
      : null;
    return el('li', {},
      el('button', { class: `pick ${chosen ? 'chosen' : ''}`, type: 'button', onclick: () => chooseOpponent(hero.id) },
        seal(hero, 'small-seal'),
        el('span', { class: 'pick-text' },
          el('span', {}, el('b', {}, hero.name), ...tags),
          el('small', { class: 'pick-stats muted' }, `算${hero.calc} 穩${5 - hero.blunder} · 攻${hero.attack} 守${hero.defense}`),
          el('small', { class: 'pick-stats muted' }, `${t.wins}勝 ${t.losses}負 ${t.draws}和`),
        ),
        del,
      ),
    );
  });
  $('opponent-list').replaceChildren(...items);
}

const FAVORITE_NAMES = { 5: '車', 6: '炮', 4: '馬' };
const TRADE_LABELS = { '-2': '極力避免換子', '-1': '不愛換子', 1: '領先就想換子', 2: '領先就簡化局面' };
const DARING_LABELS = ['', '偶爾棄子搶攻', '常棄子搶攻', '動不動就棄子搶攻'];

function flavorText(hero) {
  const parts = [];
  if (hero.favorite) parts.push(`愛用${FAVORITE_NAMES[hero.favorite] || ''}`);
  if (hero.trade) parts.push(TRADE_LABELS[hero.trade]);
  if (hero.daring) parts.push(DARING_LABELS[hero.daring]);
  return parts.join('・');
}

function renderHero() {
  const hero = currentHero();
  const children = [
    el('div', { class: 'hero-head' },
      seal(hero),
      el('div', {},
        el('h2', {}, hero.name, hero.title ? el('small', { class: 'muted' }, ` · ${hero.title}`) : null),
        hero.quote ? el('p', { class: 'quote' }, `「${hero.quote}」`) : null,
      ),
    ),
  ];
  if (state.line && !state.replay) children.push(el('p', { class: 'bubble' }, state.line));
  if (hero.blurb) children.push(el('p', { class: 'small' }, hero.blurb));
  if (hero.calc) {
    children.push(
      el('div', { class: 'meter-group' },
        el('h4', {}, '強度'),
        meter('算', hero.calc),
        meter('穩', 5 - hero.blunder),
      ),
      el('div', { class: 'meter-group' },
        el('h4', {}, '棋風'),
        meter('攻', hero.attack),
        meter('守', hero.defense),
        meter('和', hero.draw + 3, 5, DRAW_LABELS[hero.draw + 2]),
        flavorText(hero) ? el('p', { class: 'flavor' }, flavorText(hero)) : null,
      ),
    );
  }
  const card = $('hero-card');
  const next = card.cloneNode(false);
  next.append(...children);
  if (!card.isEqualNode(next)) card.replaceChildren(...next.childNodes);
}

function renderStatus() {
  const status = $('status');
  status.className = 'status';
  const r = state.replay;
  if (r) {
    const ours = r.view.seat ? `${persona(r.view.seat).name}（我方）` : state.session.user.name;
    const result = { win: `${ours}勝`, loss: `${persona(r.view.opponent_id).name}（對手）勝`, draw: '和棋' }[r.view.result];
    const odds = handicapText(r.view.handicap, r.view.player_color, ours.replace('（我方）', ''), persona(r.view.opponent_id).name);
    status.textContent = `棋譜重播：${result}（${r.view.reason}）${odds ? `　${odds}` : ''}`;
    $('ai-info').textContent = `第 ${r.step} / ${r.view.moves.length} 步${r.step ? `：${r.view.moves[r.step - 1].text}` : '（開局）'}`;
    return;
  }
  const game = state.game;
  const hero = currentHero();
  let info = '';
  const sideName = (color) => (color === 1 ? '紅' : '黑');
  if (state.setup) {
    const st = state.setup;
    const giverName = st.giver === 'ours' ? seatName() : hero.name;
    status.textContent = st.squares.length
      ? `讓子設定：${giverName}讓${handicapLabel(st.squares)}（約等於 ${st.rating} 分積分差）`
      : `讓子設定：點棋盤上${giverName}（${sideName(setupGiverColor())}方）的棋子拿掉，再點一次放回`;
    $('ai-info').textContent = '讓得剛好五五波時，輸贏的分數起伏最大；帥將不能讓。';
    return;
  }
  if (!game) {
    status.textContent = seatMode()
      ? `${seatName()}替${state.session.user.name}出陣，選先後手。`
      : `${seatName()}選好先後手，向${hero.name}挑戰。`;
  } else if (game.finished) {
    const ours = seatMode() ? `${seatName()}（我方）` : seatName();
    const text = { win: `${ours}獲勝！`, loss: `${hero.name}（對手）獲勝。`, draw: '和棋。' }[game.result];
    status.textContent = `${text}（${game.reason}）`;
    status.classList.add(game.result);
  } else if (thinking()) {
    status.textContent = `${game.ai_turn ? hero.name : seatName()}思考中…`;
    status.classList.add('thinking');
  } else if (seatMode()) {
    status.textContent = game.ai_turn
      ? `輪到${hero.name}（${sideName(game.turn)}）：按「下一步」`
      : `輪到我方（${sideName(game.turn)}）：親手下，或按「下一步」讓${seatName()}下`;
  } else if (game.ai_turn) {
    status.textContent = `${hero.name}思考中…`;
    status.classList.add('thinking');
  } else {
    status.textContent = game.check_square != null ? `將軍！輪到${seatName()}應將。` : `輪到${seatName()}下。`;
  }
  if (game && game.ai && game.ai.book) {
    info = '上一步：開局庫';
  } else if (game && game.ai) {
    const score = Math.abs(game.ai.score) > 29000 ? (game.ai.score > 0 ? '已算到殺棋' : '自知必敗') : `評估 ${game.ai.score > 0 ? '+' : ''}${game.ai.score}`;
    info = `上一步：算到第 ${game.ai.depth} 層，${(game.ai.nodes / 10000).toFixed(0)} 萬個局面，${score}`;
  }
  const notes = [];
  if (game && game.handicap && game.handicap.length) notes.push(handicapText(game.handicap, game.player_color, seatName(), hero.name));
  if (game && game.ranked === false) notes.push('王粲覆局：只記竹帛錄單局分，不計月旦評總分');
  else if (seatMode() && game && !game.finished) notes.push(`點將出陣：只記竹帛錄單局分，親手下的比例越高分越多${game.undo_count ? `；已悔棋 ${game.undo_count} 次` : ''}`);
  else if (game && game.undo_count > 0) notes.push(`已悔棋 ${game.undo_count} 次：贏了只拿 ${[100, 75, 50, 25, 0][Math.min(game.undo_count, 4)]}%，另扣 ${game.undo_count * 10} 分`);
  if (game && game.checks) {
    const mine = game.player_color === 1 ? 0 : 1;
    const tallies = [[seatMode() ? persona(state.session.seat) : null, seatName(), mine], [hero, hero.name, 1 - mine]]
      .filter(([, , side]) => game.checks[side] > 0)
      .map(([who, name, side]) => {
        const limit = who && who.surrender_checks;
        return limit ? `${name}被將軍 ${game.checks[side]} 次（不利時 ${game.scared[side]}／${limit}，滿了就投降）` : `${name}被將軍 ${game.checks[side]} 次`;
      });
    if (tallies.length) notes.push(tallies.join('，'));
  }
  if (notes.length) info = [notes.join('；'), info].filter(Boolean).join('　');
  $('ai-info').textContent = info;
}

function renderActions() {
  const actions = $('actions');
  const r = state.replay;
  if (r) {
    const playing = !!r.timer;
    const last = r.view.moves.length;
    const nav = [
      ['⏮', () => 0, '回到開局'],
      ['◀', () => r.step - 1, '上一步'],
      ['▶', () => r.step + 1, '下一步'],
      ['⏭', () => last, '最後一步'],
    ];
    const controls = `${playing} ${r.speed}`;
    if (r.controls !== controls) {
      r.controls = controls;
      const play = el('button', { class: 'primary', onclick: () => (playing ? (stopAutoplay(), render()) : startAutoplay()) }, playing ? '⏸ 暫停' : '▶ 自動播放');
      const speeds = REPLAY_SPEEDS.map(([label, ms]) => el('button', { class: r.speed === ms ? 'active' : '', onclick: () => setReplaySpeed(ms) }, label));
      actions.replaceChildren(
        el('div', { class: 'row nav' }, ...nav.map(([label, to, title]) => el('button', { title, onclick: () => replayStep(to()) }, label))),
        el('div', { class: 'row speed' }, play, ...speeds),
        el('div', { class: 'row' },
          el('button', { onclick: branchHere, title: '從目前這一步另開一盤，不計分' }, '從這步覆局（不計分）'),
          el('button', { onclick: () => { leaveReplay(); render(); } }, '返回'),
        ),
      );
    }
    actions.querySelectorAll('.nav button').forEach((button, i) => {
      const step = nav[i][1]();
      button.disabled = step < 0 || step > last || step === r.step;
    });
    return;
  }
  const game = state.game;
  const buttons = [];
  if (state.setup) {
    const st = state.setup;
    const pick = (label, active, onclick) => el('button', { class: active ? 'primary' : '', onclick }, label);
    actions.replaceChildren(
      el('div', { class: 'row' },
        pick(`${seatName()}執紅`, st.color === 1, () => updateSetup({ color: 1 })),
        pick(`${seatName()}執黑`, st.color === -1, () => updateSetup({ color: -1 })),
      ),
      el('div', { class: 'row' },
        pick(`${seatName()}讓子`, st.giver === 'ours', () => updateSetup({ giver: 'ours' })),
        pick(`${currentHero().name}讓子`, st.giver === 'theirs', () => updateSetup({ giver: 'theirs' })),
      ),
      el('div', { class: 'row' },
        el('button', { class: 'primary', onclick: () => startGame(st.color, st.squares) }, st.squares.length ? '開始讓子對局' : '開始（不讓子）'),
        el('button', { onclick: () => { state.setup = null; render(); } }, '取消'),
      ),
    );
    return;
  }
  if (seatMode() && game && !game.finished) {
    const next = el('button', { class: 'primary', onclick: step }, '下一步');
    next.disabled = thinking();
    buttons.push(next);
  }
  if (canRestart()) {
    const who = seatMode() ? seatName() : '';
    buttons.push(
      el('button', { class: buttons.length ? '' : 'primary', onclick: () => startGame(1) }, `${who}執紅先手`),
      el('button', { onclick: () => startGame(-1) }, `${who}執黑後手`),
      el('button', { onclick: openSetup }, '讓子…'),
    );
  } else {
    const undo = el('button', { onclick: undoMove, title: '悔棋：每次扣 10 分，贏了加分打折（王粲覆局、點將出陣只影響單局分）' }, game.undo_count ? `悔棋（已 ${game.undo_count} 次）` : '悔棋');
    undo.disabled = thinking() || !game.can_undo;
    const resignButton = el('button', { class: state.resignArmed ? 'danger' : '', onclick: resign }, state.resignArmed ? '確定認輸？' : '認輸');
    resignButton.disabled = thinking();
    buttons.push(undo, resignButton);
  }
  actions.replaceChildren(...buttons);
}

function renderMoves() {
  const list = $('move-list');
  const r = state.replay;
  const moves = r ? r.view.moves : state.game ? state.game.moves : [];
  const cell = (k) => {
    if (!moves[k]) return '<span class="mv"></span>';
    const current = r && r.step === k + 1 ? 'current' : '';
    return `<span class="mv ${k % 2 ? 'black' : 'red'} ${current}" data-step="${k + 1}">${moves[k].text}${moves[k].check ? '<b class="check-mark"> 將</b>' : ''}</span>`;
  };
  const rows = [];
  for (let i = 0; i < moves.length; i += 2) rows.push(`<li>${cell(i)}${cell(i + 1)}</li>`);
  patch(list, rows);
  const current = list.querySelector('.current');
  if (current) current.scrollIntoView({ block: 'nearest' });
  else if (!r) list.scrollTop = list.scrollHeight;
}

$('move-list').addEventListener('click', (event) => {
  const move = state.replay && event.target.closest('[data-step]');
  if (move) replayStep(Number(move.dataset.step));
});

let recordOf = [];
function renderRecord() {
  const session = state.session;
  if (!session) return;
  const hero = persona(currentId());
  const inputs = [session.recent, session.tallies, session.opponents, hero.id, state.replay && state.replay.view.id];
  if (inputs.every((value, i) => value === recordOf[i])) return;
  recordOf = inputs;
  const t = tally(hero.id);
  const summary = el('p', {}, `對${hero.name}：`, el('b', {}, `${t.wins} 勝 ${t.losses} 負 ${t.draws} 和`));
  const recent = session.recent.length
    ? el('ul', { class: 'recent' },
      ...session.recent.map((g) =>
        el('li', {},
          el('button', {
            class: `recent-item ${state.replay && state.replay.view.id === g.id ? 'chosen' : ''}`,
            type: 'button',
            title: '點開重播',
            onclick: () => openReplay(g.id),
          },
            el('span', { class: `badge ${g.result}` }, RESULT_TEXT[g.result]),
            ` ${g.seat ? `${persona(g.seat).name}出陣 對 ` : ''}${persona(g.opponent_id).name} · ${g.player_color === 1 ? '執紅' : '執黑'} · ${g.reason} · ${Math.ceil(g.plies / 2)} 回合${g.undo_count ? ` · 悔棋 ${g.undo_count} 次` : ''}`,
            g.delta != null ? el('span', { class: `delta ${g.delta >= 0 ? 'up' : 'down'}` }, ` ${g.delta >= 0 ? '+' : '−'}${Math.abs(g.delta)}`) : null,
            g.unranked ? el('span', { class: 'unranked' }, ` 不計總分（${g.unranked}）`) : null,
            el('small', { class: 'muted' }, ` ${g.ended_at.slice(5, 16)}`),
          ),
        ),
      ),
    )
    : el('p', { class: 'muted small' }, '還沒有完成的對局。');
  $('record').replaceChildren(summary, el('p', { class: 'muted small' }, '每盤都會自動保留，點一盤可以重播。'), recent);
}

const LINE_LABELS = ['開局', '吃大子', '將軍', '快輸', '獲勝', '輸了', '投降'];

async function prepareCustomForm() {
  if (!state.lineTemplates) {
    try {
      state.lineTemplates = await API.lineTemplates();
    } catch (error) {
      state.lineTemplates = LINE_LABELS.map(() => []);
    }
  }
  $('custom-lines').replaceChildren(...LINE_LABELS.map((label, i) => {
    const listId = `line-templates-${i}`;
    const input = el('input', { name: `line-${i}`, list: listId, maxlength: '40', placeholder: '（不說話）' });
    input.value = state.lineTemplates[i][0] || '';
    return el('label', { class: 'line-row' },
      el('span', {}, label),
      input,
      el('datalist', { id: listId }, ...state.lineTemplates[i].map((t) => el('option', { value: t }))),
    );
  }));
  updateCustomQuote();
}

async function updateCustomQuote() {
  const f = $('custom-form');
  try {
    const rating = await API.customQuote(Number(f.calc.value), Number(f.steady.value));
    $('custom-quote').textContent = `預估起始分：約 ${rating}`;
  } catch (error) {
    $('custom-quote').textContent = '';
  }
}

$('custom-form').calc.addEventListener('input', updateCustomQuote);
$('custom-form').steady.addEventListener('input', updateCustomQuote);

let resetArmed = false;
$('reset-heroes').addEventListener('click', async () => {
  const button = $('reset-heroes');
  if (!resetArmed) {
    resetArmed = true;
    button.textContent = '確定還原？帳號分數不會變';
    button.classList.add('danger');
    setTimeout(() => { resetArmed = false; button.textContent = '還原棋手初始分數'; button.classList.remove('danger'); }, 3000);
    return;
  }
  resetArmed = false;
  button.textContent = '還原棋手初始分數';
  button.classList.remove('danger');
  try {
    await API.resetHeroRatings();
    toast('人物分數已還原到初始值，帳號分數不變');
  } catch (error) {
    toast(error);
  }
});

$('open-custom').addEventListener('click', () => {
  setMenu(false);
  prepareCustomForm();
  $('custom-card').hidden = false;
  $('custom-error').textContent = '';
  $('custom-card').scrollIntoView({ block: 'nearest' });
  $('custom-form').name.focus();
});

$('custom-cancel').addEventListener('click', () => {
  $('custom-card').hidden = true;
});

for (const input of $('custom-form').querySelectorAll('input[type=range]')) {
  const out = $('custom-form').querySelector(`output[for=${input.id}]`);
  const update = () => {
    out.textContent = input.name === 'draw' ? DRAW_LABELS[Number(input.value) + 2] : input.value;
    if (input.name === 'resign') {
      const n = Number(input.value);
      $('c-resign-text').textContent = n === 0 ? '絕不投降，下到被將死為止。' : `看出 ${n} 步內要被將死就認輸。`;
    }
  };
  input.addEventListener('input', update);
  update();
}

$('custom-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  const f = event.currentTarget;
  try {
    const list = await API.createOpponent({
      name: f.name.value,
      calc: Number(f.calc.value),
      steady: Number(f.steady.value),
      attack: Number(f.attack.value),
      defense: Number(f.defense.value),
      draw: Number(f.draw.value),
      resign: Number(f.resign.value),
      lines: LINE_LABELS.map((_, i) => f[`line-${i}`].value.trim() || null),
    });
    state.session.opponents = list;
    f.name.value = '';
    $('custom-card').hidden = true;
    const created = list.filter((p) => p.custom).pop();
    if (created) await chooseOpponent(created.id);
    else render();
  } catch (error) {
    $('custom-error').textContent = String(error);
  }
});

boot();
