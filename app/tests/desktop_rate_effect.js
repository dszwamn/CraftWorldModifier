(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  const q = selector => document.querySelector(selector);
  const check = (value, message) => { if (!value) throw Error(message); };
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  function until(test, message) {
    return new Promise((resolve, reject) => {
      const observer = new MutationObserver(checkNow);
      const timeout = setTimeout(() => {
        observer.disconnect();
        reject(Error(message + ' / ' + (q('[data-live-enhancement-status]')?.textContent || '')));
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
    window.navigate('world','rates');
    await until(() => q('[data-rate-value="搬运容量"]:enabled') &&
      document.querySelectorAll('[data-rate-value]:enabled').length === 11, '倍率未完整加载');
    const beforeRows = await window.__TAURI__.core.invoke('read_dwarves');
    check(beforeRows?.ok && beforeRows.dwarves?.length, '矮人列表未读取');
    const index = beforeRows.dwarves[0].index;
    const before = await window.__TAURI__.core.invoke('get_dwarf_backpack', {idx:index});
    check(before?.ok && Number.isFinite(before.capacity), '背包容量未读取');
    const input = q('[data-rate-value="攀爬速度"]');
    const row = input.closest('.rate-row');
    const apply = row.querySelector('[data-rate-apply]');
    const toggle = row.querySelector('.switch');
    input.value = '2';
    input.dispatchEvent(new Event('input', {bubbles:true}));
    apply.click();
    await until(() => !apply.disabled && toggle.getAttribute('aria-checked') === 'true', '攀爬倍率未启用');
    const state = await window.__TAURI__.core.invoke('get_ctw_enhancement_state', {refresh:false});
    const stateRow = state.features.find(item => item.key === 'climb_speed_multiplier');
    check(stateRow?.enabled === true && Math.fround(stateRow.value) === Math.fround(2), '攀爬倍率实际读回不一致');
    await sleep(1500);
    const after = await window.__TAURI__.core.invoke('get_dwarf_backpack', {idx:index});
    check(after?.ok && Number.isFinite(after.capacity), '启用后背包容量未读取');
    result.index = index;
    result.before = before.capacity;
    result.after = after.capacity;
    result.enabled = toggle.getAttribute('aria-checked') === 'true';
    result.applied_value = stateRow.value;
    result.ok = true;
  }
  window.addEventListener('DOMContentLoaded', () => {
    run().catch(error => {result.error = String(error);})
      .finally(() => {document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);});
  }, {once:true});
})();
