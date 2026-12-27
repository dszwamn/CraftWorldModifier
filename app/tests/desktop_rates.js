// Actual WebView2 + Tauri, temporary config. Use a neutral multiplier.
(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  const q = selector => document.querySelector(selector);
  const check = (value, message) => { if (!value) throw Error(message); };
  function until(test, message) {
    return new Promise((resolve, reject) => {
      const observer = new MutationObserver(checkNow);
      const timeout = setTimeout(() => {
        observer.disconnect();
        reject(Error(message + ' / ' + (q('#shell-error')?.textContent ||
          q('[data-live-enhancement-status]')?.textContent || '')));
      }, 10000);
      function checkNow() {
        if (!test()) return;
        clearTimeout(timeout);
        observer.disconnect();
        resolve();
      }
      observer.observe(document, {subtree:true, childList:true, attributes:true,
        attributeFilter:['disabled','aria-busy','aria-checked']});
      checkNow();
    });
  }

  async function run() {
    await window.CTWLive.refresh();
    const start = performance.now();
    window.navigate('world','rates');
    const ready = () => document.querySelectorAll('[data-rate-value]:enabled').length;
    await until(() => ready() === 11, '倍率未完整加载');
    result.loadMs = Math.round(performance.now() - start);
    result.ready = ready();
    check(!q('[data-limit-key],.spell-limits,[data-limit-summary]'), '倍率页仍含法术限制');
    const box = q('[data-rate-value="攀爬速度"]');
    const toggle = box.closest('.rate-row').querySelector('.switch');
    const other = q('[data-rate-value="挖掘时间"]');
    check(other.value === '0.01', '最小倍率显示错误');
    const change = (input, value) => {
      input.value = value;
      input.dispatchEvent(new Event('input', {bubbles:true}));
    };
    change(other, '0.35');
    change(box, '1');
    check(toggle.getAttribute('aria-checked') === 'false', '未操作前已开启');
    for (const enabled of [true, false]) {
      const at = performance.now();
      toggle.click();
      check(toggle.disabled && ready() === 10, '操作期间应只禁用当前行');
      await until(() => !toggle.disabled, '切换超时');
      result[enabled ? 'enableMs' : 'disableMs'] = Math.round(performance.now() - at);
      check(toggle.getAttribute('aria-checked') === String(enabled), '开关状态错误');
      check(other.value === '0.35' && ready() === 11, '其他行被重置');
      const snapshot = await window.__TAURI__.core.invoke('get_ctw_enhancement_state', {refresh:false});
      const row = snapshot.features.find(item => item.key === 'climb_speed_multiplier');
      check(row.enabled === enabled && row.value === 1, '实际读回和界面不一致');
    }
    result.ok = true;
  }
  window.addEventListener('DOMContentLoaded', () => {
    run().catch(error => {result.error = String(error);})
      .finally(() => {document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);});
  }, {once:true});
})();
