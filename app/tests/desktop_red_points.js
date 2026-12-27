// Exercise the actual director UI, including editing, without starting a wave.
(() => {
  if(window!==window.top) return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s),field=s=>q('#director-'+s);
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(f,m)=>{const end=performance.now()+18000;while(!f()){
    if(performance.now()>end)throw Error(m+' '+(field('hint')?.textContent||''));
    await new Promise(r=>setTimeout(r,45));}};
  const set=(key,value)=>{field(key).value=value;field(key).dispatchEvent(new Event('change',{bubbles:true}));};
  const preview=async()=>{
    const button=q('[data-v2="preview-director"]');
    await wait(()=>button&&!button.disabled,'预览未就绪');
    button.click();
    await wait(()=>!button.hasAttribute('aria-busy'),'预览超时');
  };
  const chips=()=>Array.from(field('points').querySelectorAll('.point-chip'),el=>el.textContent);
  const generate=()=>q('[data-v2="generate-director"]');
  async function run(){
    await wait(()=>window.CTWLive && window.navigate && window.designState,'界面未就绪');
    window.navigate('world','director');
    await window.CTWLive.refresh();
    await wait(()=>field('strategy')&&field('event-state')?.textContent!=='正在读取','没有波次面板');
    const state=await window.__TAURI__.core.invoke('get_monster_portal_event_state');
    check(state.ok && state.detail.build===27594712,'当前构建与测试目标不同');
    check(field('canvas').hidden,'进页不应自动预览');
    set('strategy','手动选点');
    check(!field('manual-field').hidden,'手动坐标控件未显示');
    await preview();
    check(!field('canvas').hidden && generate().disabled,'空坐标不能生成');
    const data=await window.__TAURI__.core.invoke('get_portal_director_grid_map',{max_width:1000,max_height:1000});
    check(data.world_session===state.world_session&&data.signature===state.detail.signature,'不同世界');
    const canvas=field('canvas'),box=canvas.getBoundingClientRect();
    const click=(x,y)=>{const box=canvas.getBoundingClientRect();canvas.dispatchEvent(new MouseEvent('click',{bubbles:true,
      clientX:Math.round(box.left+box.width*(x+.5)/data.width),clientY:Math.round(box.top+box.height*(y+.5)/data.height)}));};
    check(Math.abs(box.width-data.width*box.height/data.height)<2,'点击范围包含地图留白 '+box.width+' x '+box.height);
    click(47,41);
    check(Math.abs(canvas.getBoundingClientRect().height-box.height)<2,'点选后地图高度变化');
    click(145,42);
    check(chips().length===2 && chips()[0].includes('47, 41')&&chips()[1].includes('145, 42'),'点击后落点错误 '+JSON.stringify(chips()));
    check(generate().disabled === !(data.phase==='夜晚'&&state.detail.state===0&&state.detail.enabled===1 &&
      !state.timer_lock?.enabled&&!state.timer_lock?.pending && !state.detail.portal_count && !state.detail.wave_count && !state.detail.spawn_tasks),'生成条件错误');
    check(q('[data-v2="wave-lock"]').getAttribute('aria-pressed')===String(!!state.timer_lock?.enabled),'锁定状态未同步');
    check(q('[data-v2="end-wave"]').disabled===!(state.detail.portal_count||state.detail.wave_count),'无活动波次不应允许结束');
    const presets=()=>q('[data-v2="director-presets"]').click();
    const preset=kind=>q('[data-live-director-preset-action="'+kind+'"]');
    presets();
    await wait(()=>field('preset-status')?.textContent.includes('已读取'),'临时方案目录读取失败');
    field('preset-name').value='双点测试';
    preset('save').click();
    await wait(()=>field('preset-selected')?.value==='双点测试','方案没有保存');
    const saved=await window.__TAURI__.core.invoke('get_portal_director_presets');
    const plan=saved.presets['双点测试'];
    check(plan.strategy==='手动选点' && plan.duration===60 && JSON.stringify(plan.points)==='[[47,41],[145,42]]','本地方案坐标或时长不匹配');
    q('[data-action="close-dialog"]').click();
    q('[data-v2="clear-director"]').click();
    check(!field('manual').value && !chips().length && generate().disabled,'清除没有移除手动坐标');
    set('duration', '96');
    presets();preset('load').click();
    check(!q('[data-live-director-presets]')&&field('duration').value==='60' && field('manual').value==='47, 41\n145, 42' && generate().disabled,'载入方案后坐标/时长错误或未要求重新预览');
    await preview();
    check(chips().length===2 && chips()[0].includes('47, 41')&&chips()[1].includes('145, 42'),'重新预览与原方案不同');
    click(47,41); check(chips().length===1 && chips()[0].includes('145, 42'),'再次点击未移除');
    q('[data-director-remove]').click();
    check(!chips().length&&generate().disabled,'清空后仍可生成');
    set('manual','47, 41\n145，42');
    await preview();
    check(chips().length===2 && !canvas.hidden,'手动坐标读取失败');
    set('manual','47,41\n47,41');
    check(generate().disabled,'输入改变后旧预览仍能提交');
    await preview();
    check(canvas.hidden && generate().disabled && field('empty').textContent.includes('重合'),'重复落点未拦截');
    set('manual','999,39');await preview();
    check(canvas.hidden && generate().disabled && field('empty').textContent.includes('越界'),'越界点未拦截');
    set('manual',Array.from({length:21},(_,i)=>i+', 40').join('\n'));await preview();
    check(canvas.hidden && generate().disabled,'超出上限未拦截');
    set('strategy','双门夹击');set('x','100');set('y','39');set('radius','10');set('height-strategy','按指定高度');
    await preview();
    check(chips().length===2 && chips()[0].includes('90, 39')&&chips()[1].includes('110, 39'),'双门预览不正确');
    set('strategy','直线排列');set('count','20');set('x','30');set('radius','3');await preview();
    check(chips().length===20 && chips()[19].includes('87, 39'),'二十点预览不正确');
    set('strategy','单门测试');set('x','47');set('y','41');await preview();
    check(chips().length===1 && chips()[0].includes('47, 41'),'单门预览不正确');
    result.wave=field('event-state').textContent;
    window.navigate('overview');
    await window.CTWLive.refresh();
    await wait(()=>q('#ov-wave')?.textContent?.includes(':'),'概览未读到红门时间');
    const current=await window.__TAURI__.core.invoke('get_wave_countdown_state');
    const [m,sec]=q('#ov-wave').textContent.split(':').map(Number);
    check(current.world_session===state.world_session && Math.abs(current.countdown_seconds-(m*60+sec))<4,'概览时间与当前游戏不同');
    check(!window.__CTW_ERRORS?.length,'脚本错误 '+window.__CTW_ERRORS?.join(' '));
    result.phase=data.phase;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e);result.details=field('hint')?.textContent;
    result.panel=q('.director-controls')?.innerText?.slice(0,230);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
