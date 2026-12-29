(() => {
  const root = document.documentElement;
  const system = matchMedia('(prefers-color-scheme: dark)');
  const key = 'majakka-theme';
  let preference;
  try {
    const saved = localStorage.getItem(key);
    if (['day', 'night'].includes(saved)) preference = saved;
  } catch {}

  function paint() {
    const night = (preference || (system.matches ? 'night' : 'day')) === 'night';
    root.dataset.mode = night ? 'night' : 'day';
    const toggle = document.querySelector('.toggle');
    if (!toggle) return;
    toggle.hidden = false;
    toggle.setAttribute('aria-label', night ? 'Use light theme' : 'Use dark theme');
    document.querySelector('.reset').hidden = !preference;
  }
  function choose(mode) {
    preference = mode;
    try {
      if (mode) localStorage.setItem(key, mode);
      else localStorage.removeItem(key);
    } catch {}
    paint();
  }
  paint();
  system.addEventListener('change', paint);
  addEventListener('pageshow', event => {
    if (event.persisted) {
      try { preference = localStorage.getItem(key); } catch {}
      paint();
    }
  });
  addEventListener('DOMContentLoaded', () => {
    paint();
    const skip = document.querySelector('.skip');
    skip.hidden = false;
    skip.onclick = () => document.querySelector('main').focus();
    const toggle = document.querySelector('.toggle');
    toggle.onclick = () => choose(root.dataset.mode === 'day' ? 'night' : 'day');
    document.querySelector('.reset').onclick = () => {
      choose(null);
      toggle.focus();
    };
    if (!navigator.clipboard) return;
    for (const pre of document.querySelectorAll('pre')) {
      const button = document.createElement('button');
      button.className = 'copy';
      button.textContent = 'Copy';
      const status = document.createElement('span');
      status.setAttribute('role', 'status');
      button.onclick = async () => {
        try {
          await navigator.clipboard.writeText(pre.textContent);
          status.textContent = 'Copied';
        } catch {
          status.textContent = 'Select the code to copy';
        }
      };
      const tools = document.createElement('div');
      tools.className = 'tools';
      tools.append(status, button);
      pre.before(tools);
    }
  });
})();
