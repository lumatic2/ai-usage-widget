// The words of the widget and of its settings window. Panel names and the labels on
// the bars are the same in both languages.
const TEXTS = {
  en: {
    'button.settings': 'Settings',
    nothing: 'Nothing to show. See the settings',
    'button.hide': 'Hide – its icon at the end of the taskbar (maybe behind ^) brings it back',
    'login.missing': 'not signed in',
    'login.expired': 'login expired',
    'login.run': (program) => `run ${program}`,
    'error.rateLimited': (wait) => `Rate limited, next try in ${wait}`,
    'error.timedOut': 'The server did not answer in time',
    'error.offline': 'Could not reach the server',
    'error.status': (status) => `Server error ${status}`,
    'error.other': (detail) => detail,
    'gemini.none': 'no quota data',
    duration: (d, h, m) => (d > 0 ? `${d}d ${h}h` : h > 0 ? `${h}h ${m}m` : `${m}m`),
    reset: (left) => `reset ${left}`,
    resetAt: (time) => `Resets ${time}`,
    age: (age) => `${age} ago`,
    'pc.waiting': (n, longest) => `${n} waiting for memory · ${longest}`,
    'pc.gpu': (temperature, load) => `Temperature ${temperature}, load ${load}`,

    'firstRun.title': 'Fuel Light — first run',
    'firstRun.lede': 'This widget uses the logins on this PC to ask for your Claude and Codex limits.',
    'firstRun.detailIntro': 'On every refresh it reads:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex login)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code>, <code>~/.claude.json</code> (Claude Code login and account)',
    'firstRun.itemOrca': 'if Orca is installed: which account it has selected, and that account\'s login',
    'firstRun.itemPc': 'CPU, memory and GPU use of the running programs',
    'firstRun.detailPromise': 'Each login goes only to the company it belongs to, to ask for your limits. The widget keeps no copy of them. It renews an expired Codex login in place.',
    'firstRun.quit': 'Quit',
    'firstRun.continue': 'Continue',
    'firstRun.panelsTitle': 'Which panels?',
    'firstRun.panelsDetail': 'The widget starts with Windows. You can change that and the panels later: the gear on it opens the settings.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude only',
    'firstRun.codexOnly': 'Codex only',

    'settings.shown': 'Shown on the widget',
    'settings.fiveHour': '5-hour',
    'settings.weekly': 'Weekly',
    'settings.models': 'Per model',
    'settings.ram': 'RAM',
    'settings.waiting': 'Waiting tasks',
    'settings.pcUsers': 'Biggest users of the PC',
    'settings.none': 'Off',
    'settings.alsoShown': 'Also show',
    'settings.account': 'Account',
    'settings.reset': 'Time to reset',
    'settings.look': 'Look',
    'settings.numbers': 'Numbers',
    'settings.used': 'Used',
    'settings.left': 'Left',
    'settings.size': 'Size',
    'settings.small': 'Small',
    'settings.medium': 'Medium',
    'settings.large': 'Large',
    'settings.xlarge': 'X-Large',
    'settings.language': 'Language',
    'settings.onTop': 'Always on top of other windows',
    'settings.general': 'General',
    'settings.claudeAccount': 'Claude account',
    'settings.sourceAuto': 'Auto (selected in Orca)',
    'settings.sourceCli': 'Claude Code login',
    'settings.startup': 'Start with Windows',
    'settings.quit': 'Quit widget'
  },
  ko: {
    'button.settings': '설정',
    nothing: '보일 것이 없습니다. 설정에서 고르세요',
    'button.hide': '숨기기 – 작업 표시줄 끝의 아이콘(안 보이면 ^ 안)을 누르면 다시 나옵니다',
    'login.missing': '로그인 필요',
    'login.expired': '로그인 만료',
    'login.run': (program) => `${program} 실행`,
    'error.rateLimited': (wait) => `요청이 많아 ${wait} 뒤 다시 읽습니다`,
    'error.timedOut': '서버가 제때 답하지 않았습니다',
    'error.offline': '서버에 연결하지 못했습니다',
    'error.status': (status) => `서버 오류 ${status}`,
    'error.other': (detail) => detail,
    'gemini.none': '한도 정보 없음',
    duration: (d, h, m) => (d > 0 ? `${d}일 ${h}시간` : h > 0 ? `${h}시간 ${m}분` : `${m}분`),
    reset: (left) => `리셋 ${left}`,
    resetAt: (time) => `${time}에 리셋`,
    age: (age) => `${age} 전`,
    'pc.waiting': (n, longest) => `메모리 기다리는 작업 ${n}개 · ${longest}`,
    'pc.gpu': (temperature, load) => `온도 ${temperature}, 사용률 ${load}`,

    'firstRun.title': 'Fuel Light — 첫 실행',
    'firstRun.lede': '이 위젯은 PC에 있는 로그인으로 Claude와 Codex 한도를 물어봅니다.',
    'firstRun.detailIntro': '갱신할 때마다 다음을 읽습니다:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex 로그인)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code>, <code>~/.claude.json</code> (Claude Code 로그인과 계정)',
    'firstRun.itemOrca': 'Orca가 설치돼 있으면 선택된 계정과 그 계정의 로그인',
    'firstRun.itemPc': '실행 중인 프로그램의 CPU, 메모리, GPU 사용량',
    'firstRun.detailPromise': '각 로그인은 그것을 발급한 회사에 한도를 물을 때만 보냅니다. 위젯이 따로 저장하지도 않습니다. 만료된 Codex 로그인은 원래 파일에서 갱신합니다.',
    'firstRun.quit': '끄기',
    'firstRun.continue': '계속',
    'firstRun.panelsTitle': '어떤 패널을 보여드릴까요?',
    'firstRun.panelsDetail': '위젯은 Windows와 함께 시작합니다. 패널도 자동 시작도 나중에 톱니 아이콘을 눌러 바꿀 수 있습니다.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude만',
    'firstRun.codexOnly': 'Codex만',

    'settings.shown': '위젯에 보일 것',
    'settings.fiveHour': '5시간',
    'settings.weekly': '주간',
    'settings.models': '모델별',
    'settings.ram': '램',
    'settings.waiting': '기다리는 작업',
    'settings.pcUsers': 'PC를 많이 쓰는 곳',
    'settings.none': '안 보기',
    'settings.alsoShown': '함께 보일 것',
    'settings.account': '계정',
    'settings.reset': '리셋까지 남은 시간',
    'settings.look': '모양',
    'settings.numbers': '숫자',
    'settings.used': '쓴 만큼',
    'settings.left': '남은 만큼',
    'settings.size': '크기',
    'settings.small': '작게',
    'settings.medium': '보통',
    'settings.large': '크게',
    'settings.xlarge': '아주 크게',
    'settings.language': '언어',
    'settings.onTop': '항상 다른 창 위에',
    'settings.general': '일반',
    'settings.claudeAccount': 'Claude 계정',
    'settings.sourceAuto': '자동 (Orca에서 고른 계정)',
    'settings.sourceCli': 'Claude Code 로그인',
    'settings.startup': 'Windows와 함께 시작',
    'settings.quit': '위젯 끄기'
  }
};

let language = 'en';

function t(key, ...values) {
  const text = TEXTS[language][key];
  return typeof text === 'function' ? text(...values) : text;
}

// Also fills in the words of the page itself.
function setLanguage(next) {
  language = next in TEXTS ? next : 'en';
  document.documentElement.lang = language;
  for (const element of document.querySelectorAll('[data-text]')) element.textContent = t(element.dataset.text);
  for (const element of document.querySelectorAll('[data-html]')) element.innerHTML = t(element.dataset.html);
  for (const element of document.querySelectorAll('[data-title]')) {
    element.title = t(element.dataset.title);
    element.setAttribute('aria-label', element.title);
  }
}
