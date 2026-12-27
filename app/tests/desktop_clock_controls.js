(() => {
  const result = { ok:false, checks:0 };
  let beforeForCleanup = null;
  const wait = async (predicate, label, timeout=12000) => {
    const start = performance.now();
    while (!(await predicate())) {
      if (performance.now() - start > timeout) throw new Error(label);
      await new Promise(resolve => setTimeout(resolve, 80));
    }
  };
  const number = value => Number.isFinite(Number(value)) ? Number(value) : null;
  const near = (a,b,t=3) => number(a)!==null && Math.abs(Number(a)-Number(b)) <= t;
  const invoke = () => window.__TAURI__?.core?.invoke;
  const read = () => invoke()('read_time');
  const clickAt = (bar, x, type) => bar.dispatchEvent(new MouseEvent(type, {
    bubbles:true, cancelable:true, button:0, clientX:x,
    clientY:bar.getBoundingClientRect().top+3
  }));
  const finish = () => {
    document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);
  };
  const run = async () => {
    await wait(() => window.CTWLive && invoke(), 'boot');
    window.navigate('basics','');
    await wait(() => document.querySelector('.day-cycle') &&
      document.querySelector('#time-clock')?.textContent !== '—', 'basics time');
    await new Promise(resolve => setTimeout(resolve, 700));
    const before = await read();
    if (!before?.ok || !before.bounds || !Number.isFinite(before.current)) {
      throw new Error('无法读取测试前时间');
    }
    beforeForCleanup = before;
    result.before = before.current;
    result.buttonsDisabled = [...document.querySelectorAll('[data-time]')].map(button => ({
      label:button.textContent, disabled:button.disabled
    }));
    const preset = document.querySelector('[data-time="白天"]');
    if (!preset) throw new Error('找不到白天快捷按钮');
    if (preset.disabled) throw new Error('白天快捷按钮被禁用');
    preset.click();
    try {
      await wait(async () => {
        const now = await read();
        return now?.ok && near(now.current, before.bounds.day_end / 2, 4);
      }, '快捷跳转未改变游戏时间');
    } catch (error) {
      result.afterPresetProbe = await read();
      result.shellError = document.getElementById('shell-error')?.textContent || '';
      result.timeText = document.getElementById('time-clock')?.textContent || '';
      result.timeNext = document.getElementById('time-next')?.textContent || '';
      result.toast = document.querySelector('.toast')?.textContent || '';
      throw error;
    }
    const afterPreset = await read();
    result.afterPreset = afterPreset.current;
    result.checks++;
    const bar = document.querySelector('.day-cycle');
    const rect = bar.getBoundingClientRect();
    if (!rect.width) throw new Error('时间条没有宽度');
    const target = 0.78;
    const x0 = rect.left + rect.width * 0.18;
    const x1 = rect.left + rect.width * target;
    clickAt(bar, x0, 'mousedown');
    clickAt(bar, x1, 'mousemove');
    clickAt(bar, x1, 'mouseup');
    await wait(async () => {
      const now = await read();
      return now?.ok && near(now.current, now.cycle * target, 5);
    }, '拖拽未改变游戏时间');
    const afterDrag = await read();
    result.afterDrag = afterDrag.current;
    result.dragTarget = afterDrag.cycle * target;
    result.checks++;
    result.ok = true;
  };
  run().catch(error => {
    result.error = String(error?.message || error);
  }).finally(async () => {
    if (beforeForCleanup && invoke()) {
      try {
        await invoke()('write_time', {
          pid: beforeForCleanup.pid,
          world_session: beforeForCleanup.world_session,
          expected_day: beforeForCleanup.day_count,
          expected_bounds: beforeForCleanup.bounds,
          seconds: beforeForCleanup.current
        });
      } catch (error) {
        result.cleanup_error = String(error?.message || error);
      }
    }
    finish();
  });
})();
