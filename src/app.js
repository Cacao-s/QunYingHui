const $ = (id) => document.getElementById(id);

const state = {
  personas: [],
  users: [],
  session: null,
  game: null,
  selected: null,
  thinking: false,
  unlockUser: null,
  resignArmed: false,
};

const RESULT_TEXT = { win: '勝', loss: '負', draw: '和' };

function persona(id) {
  return state.personas.find((p) => p.id === id) || state.personas[0];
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
    state.personas = data.personas;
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
  const list = $('user-list');
  list.replaceChildren(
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
  $('user-card').hidden = false;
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

$('switch-user').addEventListener('click', async () => {
  if (state.thinking) return;
  await API.logout();
  const data = await API.bootstrap();
  state.users = data.users;
  state.session = null;
  state.game = null;
  showLogin();
});

async function enterGame() {
  state.session = await API.session();
  state.game = state.session.game;
  state.selected = null;
  $('me-name').textContent = state.session.user.name;
  show('game');
  render();
  if (state.game && state.game.ai_turn) aiTurn();
}

async function refreshRecord() {
  const fresh = await API.session();
  state.session.tallies = fresh.tallies;
  state.session.recent = fresh.recent;
  renderRecord();
}

function legalTargets(from) {
  if (!state.game) return [];
  return state.game.legal.filter(([f]) => f === from).map(([, t]) => t);
}

function playable() {
  const game = state.game;
  return game && !game.finished && !game.ai_turn && !state.thinking;
}

$('board').addEventListener('click', async (event) => {
  if (!playable()) return;
  const game = state.game;
  const square = Board.squareAt($('board'), event, game.player_color === -1);
  if (square == null) return;

  if (state.selected != null && legalTargets(state.selected).includes(square)) {
    const from = state.selected;
    state.selected = null;
    try {
      state.game = await API.playMove(from, square);
    } catch (error) {
      toast(error);
    }
    render();
    afterMove();
    return;
  }

  const piece = game.board[square];
  const own = piece !== 0 && Math.sign(piece) === game.player_color;
  state.selected = own && state.selected !== square ? square : null;
  renderBoard();
});

function afterMove() {
  if (!state.game) return;
  if (state.game.finished) {
    refreshRecord();
  } else if (state.game.ai_turn) {
    aiTurn();
  }
}

async function aiTurn() {
  state.thinking = true;
  render();
  try {
    state.game = await API.aiMove();
  } catch (error) {
    toast(error);
  }
  state.thinking = false;
  render();
  afterMove();
}

async function startGame(color) {
  try {
    state.game = await API.startGame(persona().id, color);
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
    state.game = await API.resign();
    state.selected = null;
    render();
    refreshRecord();
  } catch (error) {
    toast(error);
  }
}

function playerMoveCount(game) {
  const first = game.player_color === 1 ? 0 : 1;
  return Math.floor((game.moves.length + 1 - first) / 2);
}

function render() {
  renderHero();
  renderBoard();
  renderStatus();
  renderActions();
  renderMoves();
  renderRecord();
}

function renderBoard() {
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

function meter(label, value) {
  const bar = el('span', { class: 'meter-bar' });
  bar.style.setProperty('--value', String(value / 5));
  return el('div', { class: 'meter' }, el('span', { class: 'meter-label' }, label), bar, el('span', { class: 'meter-value' }, value));
}

function renderHero() {
  const hero = persona(state.game ? state.game.opponent_id : undefined);
  if (!hero) return;
  $('hero-card').replaceChildren(
    el('div', { class: 'hero-head' },
      el('span', { class: 'hero-seal' }, hero.name.slice(0, 1)),
      el('div', {}, el('h2', {}, hero.name, el('small', { class: 'muted' }, ` · ${hero.title}`)), el('p', { class: 'quote' }, `「${hero.quote}」`)),
    ),
    el('p', { class: 'small' }, hero.blurb),
    el('div', { class: 'meters' }, meter('算', hero.calc), meter('攻', hero.attack), meter('守', hero.defense)),
  );
}

function renderStatus() {
  const game = state.game;
  const hero = persona(game ? game.opponent_id : undefined);
  const status = $('status');
  status.className = 'status';
  let info = '';
  if (!game) {
    status.textContent = `選擇先後手，向${hero.name}挑戰。`;
  } else if (game.finished) {
    const text = { win: '你贏了！', loss: `${hero.name}獲勝。`, draw: '和棋。' }[game.result];
    status.textContent = `${text}（${game.reason}）`;
    status.classList.add(game.result);
  } else if (state.thinking || game.ai_turn) {
    status.textContent = `${hero.name}思考中…`;
    status.classList.add('thinking');
  } else {
    status.textContent = game.check_square != null ? '將軍！輪到你應將。' : '輪到你下。';
  }
  if (game && game.ai) {
    const score = Math.abs(game.ai.score) > 29000 ? (game.ai.score > 0 ? '已算到殺棋' : '自知必敗') : `評估 ${game.ai.score > 0 ? '+' : ''}${game.ai.score}`;
    info = `上一步：算到第 ${game.ai.depth} 層，${(game.ai.nodes / 10000).toFixed(0)} 萬個局面，${score}`;
  }
  $('ai-info').textContent = info;
}

function renderActions() {
  const game = state.game;
  const actions = $('actions');
  const canRestart = !game || game.finished || (!state.thinking && playerMoveCount(game) === 0);
  if (canRestart) {
    actions.replaceChildren(
      el('button', { class: 'primary', onclick: () => startGame(1) }, '執紅先手'),
      el('button', { onclick: () => startGame(-1) }, '執黑後手'),
    );
  } else {
    const button = el('button', { class: state.resignArmed ? 'danger' : '', onclick: resign }, state.resignArmed ? '確定認輸？' : '認輸');
    button.disabled = state.thinking;
    actions.replaceChildren(button);
  }
}

function renderMoves() {
  const list = $('move-list');
  const moves = state.game ? state.game.moves : [];
  const rows = [];
  for (let i = 0; i < moves.length; i += 2) {
    rows.push(el('li', {}, el('span', { class: 'mv red' }, moves[i].text), el('span', { class: 'mv black' }, moves[i + 1] ? moves[i + 1].text : '')));
  }
  list.replaceChildren(...rows);
  list.scrollTop = list.scrollHeight;
}

function renderRecord() {
  const session = state.session;
  if (!session) return;
  const hero = persona();
  const tally = session.tallies.find((t) => t.opponent_id === hero.id) || { wins: 0, losses: 0, draws: 0 };
  const summary = el('p', {}, `對${hero.name}：`, el('b', {}, `${tally.wins} 勝 ${tally.losses} 負 ${tally.draws} 和`));
  const recent = session.recent.length
    ? el('ul', { class: 'recent' },
      ...session.recent.slice(0, 5).map((g) =>
        el('li', {},
          el('span', { class: `badge ${g.result}` }, RESULT_TEXT[g.result]),
          ` ${persona(g.opponent_id).name} · ${g.player_color === 1 ? '執紅' : '執黑'} · ${g.reason} · ${Math.ceil(g.plies / 2)} 回合`,
          el('small', { class: 'muted' }, ` ${g.ended_at.slice(5, 16)}`),
        ),
      ),
    )
    : el('p', { class: 'muted small' }, '還沒有完成的對局。');
  $('record').replaceChildren(summary, recent);
}

boot();
