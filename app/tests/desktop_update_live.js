// Explicitly opted-in network test, no install or game commands.
(() => {
  if (window !== window.top) return;
  localStorage.removeItem('ctw.updates.onStartup');
  document.addEventListener('DOMContentLoaded', async () => {
    const result = {ok:false};
    const q = selector => document.querySelector(selector);
    async function until(predicate, wait) {
      const started = performance.now();
      while (!predicate()) {
        if (performance.now() - started > wait) throw Error('等待状态变化超时');
        await new Promise(resolve => setTimeout(resolve, 80));
      }
    }
    try {
      navigate('tools', 'updates');
      await until(() => q('#update-auto')?.checked, 8000);
      await until(() => q('#update-checked')?.textContent &&
        !q('[data-v2=check-update]').disabled, 75000);
      result.status = q('#update-status').textContent;
      result.help = q('#update-info').textContent;
      result.channel = q('#update-channel').textContent;
      result.notes = q('[data-release-notes]').childElementCount;
      result.ready = !q('[data-v2=stage-update]').disabled;
      result.showAlert = !q('.up-notify').hidden;
      const isNew = result.status.startsWith('有新版本');
      if (!result.status.includes('v') || isNew !== result.showAlert ||
          (!isNew && result.ready) || q('[data-release-notes] img')) throw Error('更新中心状态与版本关系不符');
      result.ok = true;
    } catch(e) {result.error = String(e.message || e);}
    document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);
  }, {once:true});
})();
