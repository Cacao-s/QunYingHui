const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);

window.addEventListener('error', (event) => {
  invoke('log_front', { level: 'error', message: `${event.message} @ ${event.filename}:${event.lineno}` }).catch(() => {});
});

window.addEventListener('unhandledrejection', (event) => {
  invoke('log_front', { level: 'reject', message: String(event.reason) }).catch(() => {});
});

const API = {
  bootstrap: () => invoke('bootstrap'),
  createUser: (name, password) => invoke('create_user', { name, password: password || null }),
  login: (userId, password) => invoke('login', { userId, password: password || null }),
  logout: () => invoke('logout'),
  session: () => invoke('session'),
  chronicle: () => invoke('chronicle'),
  gameScores: () => invoke('game_scores'),
  resetHeroRatings: () => invoke('reset_hero_ratings'),
  lineTemplates: () => invoke('line_templates'),
  customQuote: (calc, steady) => invoke('custom_quote', { calc, steady }),
  selectOpponent: (opponentId) => invoke('select_opponent', { opponentId }),
  selectSeat: (seat) => invoke('select_seat', { seat }),
  seatMove: () => invoke('seat_move'),
  gameReplay: (gameId) => invoke('game_replay', { gameId }),
  gameList: () => invoke('game_list'),
  resumeGame: (gameId) => invoke('resume_game', { gameId }),
  branchFrom: (gameId, ply) => invoke('branch_from', { gameId, ply }),
  createOpponent: (spec) => invoke('create_opponent', spec),
  deleteOpponent: (opponentId) => invoke('delete_opponent', { opponentId }),
  startGame: (opponentId, color, handicap = []) => invoke('start_game', { opponentId, color, handicap }),
  handicapQuote: (squares) => invoke('handicap_quote', { squares }),
  playMove: (from, to) => invoke('play_move', { from, to }),
  aiMove: () => invoke('ai_move'),
  undoMove: () => invoke('undo_move'),
  resign: () => invoke('resign'),
};

function patch(parent, items) {
  const before = parent.items || [];
  if (!before.length) {
    parent.innerHTML = items.join('');
  } else {
    items.forEach((html, i) => {
      if (i >= before.length) parent.insertAdjacentHTML('beforeend', html);
      else if (html !== before[i]) parent.children[i].outerHTML = html;
    });
    while (parent.children.length > items.length) parent.lastElementChild.remove();
  }
  parent.items = items;
}

let toastTimer = null;
function toast(message) {
  const node = document.getElementById('toast');
  node.textContent = String(message);
  node.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { node.hidden = true; }, 3200);
}
