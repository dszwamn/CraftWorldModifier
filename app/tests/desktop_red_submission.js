// Opt-in WebView2 smoke test. Requires Rust's live preflight and an idle night.
// It makes one UI submission and closes only the matching new wave.
(() => {
  const target=/*EXPECTED_WAVE*/null;
  if(!target || window!==window.top) return;
  const q=s=>document.querySelector(s);
  const control=s=>q('#director-'+s);
  const button=s=>q('[data-v2="'+s+'"]');
  const result={ok:false};
  const verify=(v,m)=>{if(!v) throw Error(m);};
  async function wait(test,message,ms=12000) {
    const until=performance.now()+ms;
    while(!test()){
      if(performance.now()>until)throw Error(message);
      await new Promise(resolve=>setTimeout(resolve,12));
    }
  }
  const change=(field,value)=>{
    control(field).value=value;
    control(field).dispatchEvent(new Event('change',{bubbles:true}));
  };
  const wave=()=>window.__TAURI__.core.invoke('get_monster_portal_event_state');
  const here=r=>r.ok && r.world_session===target.token && r.pid===target.pid &&
    r.detail.signature===target.signature && r.detail.build===27594712;
  const idle=r=>here(r)&&r.detail.enabled===1&&r.detail.state===0 &&
    ['portal_count','wave_count','spawn_tasks'].every(k=>r.detail[k]===0);
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'未加载');
    window.navigate('world','director');
    await window.CTWLive.refresh();
    change('strategy','手动选点');
    change('manual',target.points.map(p=>p.join(', ')).join('\n'));
    change('duration','60');
    button('preview-director').click();
    const generate=button('generate-director');
    await wait(()=>!generate.disabled,'预览不可提交',5000);
    const before=await wave();
    verify(idle(before)&&before.detail.countdown>60,'本局不可用或非空闲');
    result.before=before.detail.countdown;
    verify(control('points').childElementCount===target.points.length,'数量不一致');
    const started=performance.now();
    generate.click();
    const start=q('[data-live-director-confirm]');
    verify(start&&!start.disabled&&target.points.every(([x,y])=>
      q('.director-confirm-list')?.textContent.includes('('+x+', '+y+')')),'未确认预览位置');
    start.click();
    await wait(()=>!start.isConnected&&generate.getAttribute('aria-busy')==='false','生成请求超时',8000);
    const active=await wave();
    const detail=active.detail;
    result.display=control('actual').textContent;
    result.notice=control('hint').textContent;
    result.active=[detail?.countdown,detail?.portal_count,detail?.wave_count,detail?.spawn_tasks];
    result.sites=detail?.sites;
    verify(here(active)&&detail.portal_count===target.points.length &&
      target.points.every(([x,y])=>detail.sites?.some(s=>s.col===x&&s.row===y)),'不是本次指定的红门');
    const blocked=generate.disabled;
    const end=button('end-wave');
    verify(!end.disabled,'结束按钮不可用');
    end.click();
    const confirm=q('[data-live-end-wave-confirm]');
    verify(confirm,'未出现结束确认');
    confirm.click();
    await wait(()=>!confirm.isConnected && !generate.disabled,'结束或重新启用失败',4200);
    const after=await wave();
    result.elapsed=Math.round(performance.now()-started);
    result.after=after.detail?.countdown;
    verify(idle(after)&&Math.abs(result.after-result.before)<3,'波次未清空或计时未恢复');
    verify(blocked&&result.notice.includes('落点已核对'),'未反馈实际结果或仍可重复提交');
    verify(target.points.every(([x,y])=>result.display.includes('('+x+', '+y+')')),'活动坐标未显示');
    verify(detail.countdown>57&&detail.countdown<=60&&detail.wave_count===0&&detail.spawn_tasks>0,'活动状态异常');
    verify(control('event-state').textContent==='等待下一波' && end.disabled,'导演页未恢复');
    window.navigate('overview');
    await window.CTWLive.refresh();
    await wait(()=>q('#ov-wave')?.textContent?.includes(':'),'概览无倒计时',4500);
    result.overview=q('#ov-wave').textContent;
    const [minutes,seconds]=result.overview.split(':').map(Number);
    verify(Math.abs(minutes*60+seconds-(await wave()).detail.countdown)<4,'概览时间不同步');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=e.message; result.hint=control('hint')?.textContent;
    result.dialog=q('[role="dialog"]')?.innerText.slice(0,150);
    result.page=window.designState?.page;
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
