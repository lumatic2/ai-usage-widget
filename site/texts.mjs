// The words of the page. {name} is the widget's.
const github = 'https://github.com/lumatic2/fuel-light';

export const texts = {
  en: {
    title: '{name}: Claude Code and Codex limits on your Windows desktop',
    description: 'A small, free Windows widget that stays on top and shows how much of your Claude Code and Codex limits you have used, and when they reset.',
    h1: 'Your Claude and Codex limits, always in sight',
    lede: 'A small widget that floats above your work on Windows. It shows how much of your 5‑hour and weekly limits you have used, and when they reset.',
    download: 'Download for Windows',
    agentLink: 'Let your agent install it',
    small: 'Free and open source · Windows 10, 11 · 4 MB',
    desktopLabel: 'The widget on a desktop',
    settingsTitle: '{name} settings',
    close: 'Close',
    tray: 'Show or hide the widget',
    caption: 'This is the real widget with sample numbers. The gear opens its settings.',
    facts: [
      ['It turns yellow, then red', 'The numbers turn yellow when 70% is used and red at 90%, so you notice them out of the corner of your eye.'],
      ['It follows your account', 'Switch accounts in Claude Code, Codex or Orca, and within seconds it shows the limits of that one.'],
      ['It shows what you choose', 'Switch every panel and bar on or off, pick a size, and see what is used or what is left.']
    ],
    agentTitle: 'Let your agent install it',
    agentText: 'Paste this into Claude Code, Codex or any other agent that can run commands on your PC.',
    prompt: 'Install {name} on this PC. The steps are here: https://widget.askewly.com/install.md',
    copy: 'Copy',
    copied: 'Copied',
    steps: 'Read the steps',
    notesTitle: 'Before you install',
    notes: [
      ['Windows may warn you', `The installer isn’t code-signed, so Windows may say “Windows protected your PC”. Choose <b>More info</b>, then <b>Run anyway</b>. <a href="${github}#from-the-command-line">GitHub can confirm</a> that the file was built from the public source code.`],
      ['It only asks for your limits', 'It uses the logins that Claude Code and Codex keep on your PC. Each one goes only to the company it belongs to, to ask for your limits. We have no server and collect nothing.'],
      ['It isn’t affiliated with Anthropic or OpenAI', 'Askewly makes it.']
    ],
    versions: 'All versions',
    license: 'MIT license'
  },
  ko: {
    title: '{name}: Claude Code와 Codex 한도를 보여 주는 Windows 위젯',
    description: 'Claude Code와 Codex 한도를 얼마나 썼고 언제 리셋되는지 늘 화면 위에 보여 주는 작은 무료 Windows 위젯입니다.',
    h1: 'Claude와 Codex 한도가 늘 보입니다',
    lede: '작업하는 화면 위에 떠 있는 작은 Windows 위젯입니다. 5시간 한도와 주간 한도를 얼마나 썼는지, 언제 리셋되는지 바로 볼 수 있습니다.',
    download: 'Windows용 다운로드',
    agentLink: '에이전트에게 맡기기',
    small: '무료 오픈소스 · Windows 10, 11 · 4MB',
    desktopLabel: '바탕 화면에 떠 있는 위젯',
    settingsTitle: '{name} 설정',
    close: '닫기',
    tray: '위젯 보이기 또는 숨기기',
    caption: '예시 숫자를 넣은 실제 위젯입니다. 톱니바퀴를 누르면 설정이 열립니다.',
    facts: [
      ['한도가 가까워지면 색이 바뀝니다', '70%\u2060를 쓰면 숫자가 노란색, 90%\u2060를 쓰면 빨간색으로 바뀝니다. 곁눈으로도 알아볼 수 있습니다.'],
      ['계정을 바꾸면 따라 바뀝니다', 'Claude Code, Codex, Orca에서 계정을 바꾸면 몇 초 안에 그 계정의 한도를 보여 줍니다.'],
      ['필요한 것만 남길 수 있습니다', '패널과 막대를 하나씩 켜고 끌 수 있습니다. 크기를 고르고, 쓴 만큼 보일지 남은 만큼 보일지도 정할 수 있습니다.']
    ],
    agentTitle: '에이전트에게 설치를 맡길 수 있습니다',
    agentText: 'Claude Code나 Codex처럼 PC에서 명령을 실행하는 에이전트에 이 문장을 붙여 넣으세요.',
    prompt: '이 PC에 {name} 설치해 줘. 방법은 여기 있어: https://widget.askewly.com/install.md',
    copy: '복사',
    copied: '복사했습니다',
    steps: '설치 방법 읽기',
    notesTitle: '설치하기 전에',
    notes: [
      ['Windows가 경고할 수 있습니다', `설치 파일에 서명이 없어서 ‘Windows의 PC 보호’ 창이 뜰 수 있습니다. <b>추가 정보</b>를 누른 뒤 <b>실행</b>을 누르면 설치가 시작됩니다. 공개된 소스로 만든 파일이 맞는지는 <a href="${github}#from-the-command-line">GitHub에서 확인</a>할 수 있습니다.`],
      ['로그인은 한도를 물을 때만 씁니다', 'Claude Code와 Codex가 PC에 저장해 둔 로그인을 씁니다. 각 로그인은 그것을 발급한 회사에 한도를 물을 때만 보냅니다. 어스큐리 서버는 없고, 모으는 정보도 없습니다.'],
      ['Anthropic이나 OpenAI의 제품이 아닙니다', '어스큐리가 만들었습니다. 두 회사가 만들거나 보증하지 않습니다.']
    ],
    versions: '모든 버전',
    license: 'MIT 라이선스'
  }
};
