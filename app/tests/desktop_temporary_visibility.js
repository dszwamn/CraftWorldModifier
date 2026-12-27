// Opt-in in a hidden isolated window. Only touch the scene-light switch.
// The Rust test also runs normal application cleanup on failure or timeout.
(() => {
  if (window !== window.top) return;
  const out={ok:false,checks:0};
  const q=selector=>document.querySelector(selector);
  const check=(v,why)=>{if(!v)throw Error(why);out.checks++;};
  const wait=async(predicate,label)=>{
    const deadline=performance.now()+12000;
    while(!predicate()){
      if(performance.now()>=deadline)throw Error(label+' '+(q('[data-map-visibility]')?.title||''));
      await new Promise(resolve=>setTimeout(resolve,45));
    }
    out.checks++;
  };
  const mapButton='[data-map-visibility]';
  const effectButton='.live-world [aria-label="全图可见"]';
  const ready=(selector,on)=>q(selector+':enabled')?.getAttribute('aria-checked')===String(on);
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate&&window.__TAURI__?.core,'ready');
    const api=window.__TAURI__.core.invoke;
    out.version=window.__CTW_LIVE_VERSION;
    navigate('map');
    await CTWLive.refresh();
    await wait(()=>ready(mapButton,false),'start with light off');
    const original=await api('map_scan');
    check(original.ok&&original.explored.length===original.width*original.height,'original map');
    const mapEdit=q('[data-map-write-toggle]').getAttribute('aria-checked');
    const preference=q('#map-fog').checked;
    out.cells=original.explored.length;
    out.fogged=original.explored.filter(n=>!n).length;
    out.edit=mapEdit;
    out.states=[];
    const compare=async(on)=>{
      const current=await api('get_other_features');
      const row=current.features?.find(r=>r.key==='reveal_map');
      check(current.ok&&current.pid===original.pid&&current.world_session===original.world_session,'current session');
      check(row?.temporary===true&&row.status===(on?'on':'off')&&row.patch_count===0,'live render setting');
      const data=await api('map_scan');
      check(data.ok&&data.world_session===original.world_session&&data.signature===original.signature,'same world');
      check(data.explored.length===out.cells&&data.explored.every((v,i)=>v===original.explored[i]),'exploration changed');
      check(data.area_undo?.id===original.area_undo?.id,'range undo changed');
      out.states.push(row.status);
    };
    await compare(false);
    q(mapButton).click();
    await wait(()=>ready(mapButton,true),'map enable');
    check(!q('#map-fog').checked&&q('#map-fog').disabled,'tool mirror');
    check(q('[data-map-write-toggle]').getAttribute('aria-checked')===mapEdit,'editing state');
    await compare(true);
    navigate('world');
    await wait(()=>ready(effectButton,true),'shared switch');
    q(effectButton).click();
    await wait(()=>ready(effectButton,false),'world disable');
    await compare(false);
    navigate('map');
    await wait(()=>ready(mapButton,false),'return to map');
    check(q('#map-fog').checked===preference&&!q('#map-fog').disabled,'restore preference');
    check(!window.__CTW_ERRORS?.length,'no script errors');
    // Also exercise the tool's automatic exit restoration, without changing
    // game slots or writing anything to a save file.
    q(mapButton).click();
    await wait(()=>ready(mapButton,true),'enable before exit');
    await compare(true);
    out.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    out.error=String(e?.message||e).slice(0,300);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(out);}),{once:true});
})();