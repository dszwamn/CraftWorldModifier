// Real desktop path, no time or game-file writes. Any existing box stays closed.
(() => {
  if (window!==window.top) return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s);
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  async function wait(f,m){
    const start=performance.now();
    while(!f()){
      if(performance.now()-start>15000)throw Error(m+' '+(q('#pandora-status')?.textContent||''));
      await new Promise(resolve=>setTimeout(resolve,70));
    }
  }
  async function run(){
    await wait(()=>window.navigate&&window.CTWLive,'initialize');
    window.navigate('world','pandora');
    await window.CTWLive.refresh();
    const invoke=window.__TAURI__.core.invoke;
    const current=await invoke('get_pandora_status');
    check(current.ok && current.pid && current.world_session?.length===64,current.error||'未读取本局');
    await wait(()=>q('[data-live-pandora-event]')&&q('#pandora-status')?.textContent.match(/开盒|秒|正在寻找/),'读取计时与目录');
    result.catalog=document.querySelectorAll('[data-live-pandora-event]').length;
    result.phase=current.phase;
    result.seconds=current.countdown_seconds;
    result.chests=current.chest_count;
    result.ms=current.read_ms;
    check(result.catalog>0,'事件目录为空');
    check(!current.restart_required && !current.read_only && current.executed===false,'会话能力标记不匹配');
    q('[data-live-pandora-event]').click();
    await wait(()=>q('[data-pq="add"]:enabled'),'无法整理队列');
    if(current.chest_count>0){
      const box=current.chests[0];
      const status=q('#pandora-status').textContent;
      check(status.includes('开盒')&&status.includes(box.col+', '+box.row),'等待开盒位置缺失');
      check(q('[data-live-pandora-apply]').disabled && q('[data-live-pandora-force]').disabled &&
        q('[data-pq="dispatch"]').disabled,'现有盒子期间可误提交');
      check(!q('[data-pandora-locate]').hidden,'缺少地图定位');
      q('[data-pandora-locate]').click();
      await wait(()=>window.designState.page==='map'&&window.designState.mapCell?.col===box.col,'定位失败');
      check(window.designState.mapCell.row===box.row,'定位行错误');
      result.cell=[box.col,box.row];
      window.navigate('world','pandora');
      await wait(()=>q('#pandora-status')?.textContent.includes('开盒'),'返回未更新');
      const after=await invoke('get_pandora_status');
      check(after.world_session===current.world_session&&after.chests.some(c=>c.serial===box.serial),'现有盒子变化');
    }else if(current.phase==='countdown'){
      await wait(()=>!q('[data-live-pandora-apply]').disabled,'无法设置倒计时');
      check(!q('[data-live-pandora-force]').disabled||q('#pandora-override-status').textContent.includes('预设'),'预设状态');
      if(!q('[data-live-pandora-force]').disabled){
        q('[data-live-pandora-force]').click();
        check(q('.dialog').textContent.includes('无需重启'),'未显示当前生效时机');
        q('#overlay-root').replaceChildren();
      }
    }
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e.message||e);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
