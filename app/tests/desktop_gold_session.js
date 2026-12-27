// Runs in a hidden WebView with a temporary configuration and no save roots.
(() => {
  'use strict';
  if (window!==window.top) return;
  const q=s=>document.querySelector(s);
  const button=s=>q('[data-v2="'+s+'"]');
  const result={ok:false,checks:0};
  const check=(condition,msg)=>{if(!condition) throw Error(msg); result.checks++;};
  const wait=async(test,why)=>{
    const start=performance.now();
    while (!test()) {
      if (performance.now()-start>9000) throw Error(why+' '+(q('#gold-notice')?.textContent||''));
      await new Promise(done=>setTimeout(done,70));
    }
  };
  function change(id,value,event='input') {
    const node=q('#'+id);
    node.value=value;
    node.dispatchEvent(new Event(event,{bubbles:true}));
  }
  const run=async()=>{
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const status=await invoke('connection_status');
    check([27313933,27408575,27501645].includes(status.read_only_build),'requires read-only build');
    const writable=status.read_only_build===27501645;
    const before=await invoke('read_basics');
    check(before.pid===status.pid && Number.isInteger(before.gold) && /^[a-f0-9]{64}$/.test(before.world_session),'balance');
    window.navigate('basics');
    await window.CTWLive.refresh();
    check(q('#gold-target').value===String(before.gold),'displayed amount');
    if (!writable) check(q('#gold-mode').hidden && q('[data-action="apply-gold"]').disabled,'no edit');
    // The world is running. Compare the same world across two adjacent reads,
    // not against XP captured before the WebView finished rendering.
    const [mana,xp,shown]=await Promise.all(
      ['get_mana_control_state','get_xp_control_state','read_basics'].map(k=>invoke(k)));
    for (const r of [mana,xp]) {
      check(r.ok && r.pid===before.pid && r.world_session===before.world_session,'resource world');
    }
    check(shown.pid===before.pid && shown.world_session===before.world_session,'same world');
    check(mana.current===shown.mana_current && mana.maximum===shown.mana_max && mana.current>=0 &&
      mana.maximum>0 && mana.current<=mana.maximum,'mana pair '+[mana.current,mana.maximum,shown.mana_current,shown.mana_max]);
    check(xp.xp===shown.xp && xp.level===shown.level && xp.level_start_xp===shown.level_start_xp &&
      xp.next_xp===shown.xp_next && xp.level_start_xp<=xp.xp && xp.xp<xp.next_xp,
      'level window '+[xp.xp,xp.level,xp.level_start_xp,xp.next_xp]+' / '+[shown.xp,shown.level,shown.level_start_xp,shown.xp_next]);
    if (!writable) {
      check(q('#mana-mode').hidden && q('[data-action="restore-mana"]').hidden &&
        q('[data-action="apply-mana"]').disabled && q('[data-action="fill-mana"]').disabled,'no mana edit');
      check(q('#level-target').disabled && q('[data-action="apply-level"]').disabled,'no level edit');
    }
    const time=await invoke('read_time');
    check(time.ok && time.pid===before.pid && time.world_session===before.world_session,'clock source');
    check(Number.isFinite(time.current) && time.current>=0 && time.current<=time.cycle &&
      time.bounds.cycle===time.cycle && time.bounds.sunset_mid<=time.bounds.night_begin &&
      time.bounds.night_end<=time.bounds.sunrise_mid,'clock range');
    if (!writable) check(q('.day-cycle').getAttribute('aria-disabled')==='true' &&
      [...document.querySelectorAll('[data-time],[data-speed],[data-action="custom-time"]')].every(b=>b.disabled),
      'read only clock');
    check(q('#speed-preview').disabled===!writable && q('#clock-rate').textContent.includes('设定'),'custom speed access');
    check(q('[aria-label="锁定游戏时刻"]')&&q('[aria-label="锁定游戏速度"]'),'inline clock controls');
    result.clock=[time.day_count,time.phase,time.cycle,time.speed,time.active_speed];
    window.navigate('basics','rules');
    await window.CTWLive.refresh();
    const initial=await invoke('get_gold_economy_state');
    const clocks=await invoke('get_timer_locks');
    check(clocks.pid===before.pid && clocks.world_session===before.world_session,'timer identity');
    if (!writable) check(clocks.pandora_supported===false && !clocks.locks.pandora.pending,'read-only precheck');
    if (!writable) {
      for (const name of ['经验数值','当前法力','法力上限','游戏时刻','游戏速度','红门倒计时','潘多拉倒计时']) {
        const control=q('[aria-label="锁定'+name+'"]');
        check(control.disabled && control.getAttribute('aria-checked')==='false',name);
      }
      check(button('apply-reserve').disabled && button('stop-reserve').disabled &&
        [...document.querySelectorAll('[data-mana-percent]')].every(b=>b.disabled),'no mana rule');
      check(['apply-v2-level','apply-progress','next-xp','next-level'].every(k=>button(k).disabled)
        && !button('refresh-xp').disabled,'xp view only');
    }
    check(q('#live-xp-balance').textContent.includes('Lv.'+xp.level),'level displayed');
    check(initial.pid===status.pid && initial.world_session===before.world_session && initial.current===before.gold,'identity');
    check(initial.rule===null && initial.presets?.['异常样本']?.floor===-1,'isolated configuration');
    if (!writable) check(button('apply-gold-rule').disabled && button('stop-gold-rule').disabled &&
      q('[aria-label="锁定金币数量"]').disabled,'no live rule or lock');
    const menu=()=>button('save-rule-profile'), op=k=>q('[data-preset-op="'+k+'"]');
    menu().click();
    change('gold-choice','异常样本','change');
    check(op('copy').disabled && op('rename').disabled && op('load').disabled,'invalid data protected');
    q('.dialog-head [data-action="close-dialog"]').click();
    change('v2-gold-mode','上下限区间');
    change('v2-gold-floor','0');
    change('v2-gold-ceiling','900');
    for (const [action,source,name] of [['save',null,'本地甲'],['copy','本地甲','本地乙'],['rename','本地乙','本地丙']]) {
      await wait(()=>!menu().disabled,'menu');
      menu().click();
      if(source) change('gold-choice',source,'change');
      check(!op(action).disabled,action+' available');
      change('gold-preset-name',name);
      op(action).click();
      await wait(()=>!q('#gold-library') && !menu().disabled,action);
      const data=await invoke('get_gold_economy_state');
      const rule=data.presets[name];
      check(rule?.mode==='floor' && rule.floor===0 && rule.ceiling===900 && rule.fixed===null,action+' reload');
      check(!data.rule && data.current===before.gold && data.world_session===before.world_session,action+' read only');
    }
    window.navigate('basics');
    window.navigate('basics','rules');
    await window.CTWLive.refresh();
    await wait(()=>!menu().disabled,'menu reopen');
    q('[data-gold-preset="测试档"]').click();
    check(q('#v2-gold-ceiling').disabled && !q('#v2-gold-ceiling').value,'fixed without stale cap');
    menu().click();
    change('gold-choice','本地丙','change');
    check(![...q('#gold-choice').options].some(o=>o.value==='本地乙'),'rename');
    op('load').click();
    check(q('#v2-gold-mode').value==='上下限区间' && q('#v2-gold-floor').value==='0' &&
      q('#v2-gold-ceiling').value==='900' && !q('#v2-gold-ceiling').disabled,'load');
    const after=await invoke('read_gold');
    check(after.pid===before.pid && after.world_session===before.world_session && after.value===before.gold,'unchanged balance');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.balance=after.value;
    result.mana=[mana.current,mana.maximum];
    result.level=[xp.level,xp.xp,xp.level_start_xp,xp.next_xp];
    result.initialXp=before.xp;
    result.build=status.read_only_build;
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,210);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
