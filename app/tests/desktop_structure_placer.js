// Use the real WebView and game map, cancel every preview. This test never
// calls a generation or removal command and guards all final submit buttons.
(()=>{
  if(window!==window.top)return;
  const result={ok:false,checks:0,plans:[]},q=s=>document.querySelector(s);
  const field=k=>q('#structure-placer [data-place-'+k+']');
  const check=(v,msg)=>{if(!v)throw Error(msg);result.checks++;};
  let attempted=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest?.('[data-place-confirm],[data-site-confirm]'))return;
    e.stopImmediatePropagation();e.preventDefault();attempted=true;
  },true);
  const wait=async(fn,label)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>16000)throw Error(label+' · '+(field('status')?.textContent||'')+' · '+(field('note')?.textContent||''));
      await new Promise(r=>setTimeout(r,55));
    }
    check(true,label);
  };
  const clickAt=(u,v)=>{
    const c=field('map'),r=c.getBoundingClientRect();
    c.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:r.x+r.width*u,clientY:r.y+r.height*v}));
  };
  async function inspect(file,count,choose=true) {
    if(choose)q('[data-place-file="'+file+'"]').click();
    await wait(()=>q('#structure-placer[data-phase="browse"]')&&field('title').title.includes(file)&&field('variant').options.length===count&&field('size').textContent.includes('×'),file);
    check(field('sample').width>0&&field('map').width>0,'canvases');
    check(!field('overwrite').checked&&!field('tiles-only').checked,'no accidental overwrite');
    clickAt(.3,.07);
    const x=field('x').valueAsNumber;
    check(x>1&&field('y').valueAsNumber>=0,'map click');
    field('map').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
    check(field('x').valueAsNumber===x+1,'nudge');
    if(field('preview').disabled)throw Error(file+' · '+field('status').textContent+' · '+field('note').textContent);
    field('preview').click();
    await wait(()=>q('#structure-placer[data-phase="confirm"]')||field('status').dataset.tone==='error','preview '+file);
    check(!field('confirm').hidden&&!field('confirm').disabled,field('status').textContent);
    result.plans.push([file,field('size').textContent,field('status').textContent]);
    field('cancel').click();
    check(field('confirm').hidden,'cancel');
  }
  async function fixtures(file, expected, flags={}) {
    q('[data-place-file="'+file+'"]').click();
    await wait(()=>q('#structure-placer[data-phase="browse"]')&&field('title').title.includes(file),'room '+file);
    if (flags.room) check(field('method').value==='room',file+' expected room mode '+field('method').title);
    const method=flags.fill ? 'room-stones' : flags.room ? 'room' : flags.stones ? 'stones' : 'layers';
    if (field('method').value!==method) {
      field('method').value=method;
      field('method').dispatchEvent(new Event('change',{bubbles:true}));
      check(field('method').value===method,file+' missing mode '+method);
    }
    // Use the sky for a cancellable preview only. No test can confirm.
    for (const [k,val] of [['x','32'],['y','1']]) {
      field(k).value=val;
      field(k).dispatchEvent(new Event('input',{bubbles:true}));
    }
    if(flags.room) {
      if(file==='primal_golem_room_17.map')check(field('point-rows').textContent.includes('熔岩魔像')&&field('point-rows').textContent.includes('焦黑石'),file+' spawn and stones');
      check(!field('empty').hidden&&!field('empty').disabled,file+' empty search');
      field('empty').click();
      check(!field('overwrite').checked && !field('tiles-only').checked && !field('accept').checked,file+' isolated controls');
    }
    if (flags.note) check(field('attachment-summary').textContent.includes(flags.note),file+' note');
    if (flags.tiles) {
      check(field('preview').disabled && field('point-rows').textContent.includes('没有同名独立物件'), 'no invented block Item');
      field('tiles-only').click();
    }
    if (flags.repair) {
      check(!field('repairs').hidden && !field('suggest').disabled,'support selection');
      field('suggest').click();
      check(field('total').textContent.includes('补点 '+flags.repair),'suggested '+file);
    }
    if (flags.accept) {
      check(field('preview').disabled && !field('accept').checked,'no inferred consent '+file);
      field('accept').click();
    }
    if (field('preview').disabled) throw Error(file+' preview blocked '+field('status').textContent);
    field('preview').click();
    await wait(()=>!field('confirm').hidden || field('status').dataset.tone==='error','fixture preview '+file);
    const text=field('status').textContent;
    check(!field('confirm').hidden && text.includes('生成 '+expected+' 个对象'),file+' '+text);
    if(flags.room)check(text.includes('整座加载')&&text.includes(flags.room),file+' '+text);
    if(flags.stones)check(text.includes('两处焦黑石前景'),file+' '+text);
    if(flags.skip)check(text.includes('跳过 '+flags.skip+' 条'),'skipped '+file);
    result.plans.push([file,field('size').textContent,text]);
    field('cancel').click();
    check(field('confirm').hidden && !attempted,'cancel '+file);
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'init');
    navigate('map');await CTWLive.refresh();
    check(q('.side-tools > span').textContent==='版本 '+window.__CTW_LIVE_VERSION,'revision');
    result.version=window.__CTW_LIVE_VERSION;
    q('[data-structure-generate="map"]').click();
    await wait(()=>field('map')&&field('map').clientWidth,'map shortcut');
    check(!q('[data-place-file][aria-pressed="true"]'),'no default selection');
    result.templates=field('list').children.length;
    const filter=(fieldName,value,type)=>{
      const input=field(fieldName);
      input.value=value;
      input.dispatchEvent(new Event(type,{bubbles:true}));
    };
    filter('scope','new','change');
    check(field('list').children.length===141,'new fixture files '+field('count').textContent);
    filter('search','铁路转辙机','input');
    check(!!q('[data-place-file="room_mine_01.map"]'),'find by fixture name');
    filter('search','','input');
    filter('scope','repair','change');
    check(field('list').children.length===4,'repairable files');
    filter('scope','large','change');
    check(field('list').children.length===7,'large files');
    filter('scope','','change');
    await fixtures('room_mine_01.map',1,{note:'保留模板前景',accept:true});
    await fixtures('tf_left_bridge.map',1,{note:'上方一格'});
    await fixtures('ww_warehouse_02.map',1,{note:'可能生成生物',accept:true});
    await fixtures('stone_eater_room_18.map',9,{note:'同格组合'});
    await fixtures('stone_eater_room_04.map',8,{repair:1,accept:true});
    await fixtures('ww_portal_01.map',5,{repair:1,accept:true});
    await fixtures('aliens_room_2.map',28,{note:'合并',accept:true});
    await fixtures('l1_coop_castle.map',5,{accept:true,skip:7});
    await fixtures('primal_golem_room_17.map',0,{tiles:true});
    filter('scope','room','change');
    check(field('list').children.length===3,'castle and golem room scope');
    await fixtures('l1_coop_castle.map',5,{accept:true,room:'7 条出生标记'});
    await fixtures('l1_coop_castle_old.map',2,{accept:true,room:'5 条出生标记'});
    await fixtures('primal_golem_room_17.map',0,{accept:true,room:'另核对 2 处焦黑石'});
    await fixtures('primal_golem_room_17.map',0,{accept:true,stones:true});
    await fixtures('primal_golem_room_17.map',0,{accept:true,room:'最多 2 处',fill:true});
    filter('scope','','change');
    await inspect('room_mine_24.map',1);
    await inspect('portal.map',24);
    await inspect('primal_portal.map',24);
    field('variant').value='2';
    field('variant').dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>field('variant').value==='2'&&q('#structure-placer[data-phase="browse"]'),'segmented variant');
    check(field('confirm').hidden,'new layout without approval');
    q('.dialog [data-action="close-dialog"]').click();
    navigate('map','structures');await CTWLive.refresh();
    await wait(()=>q('[data-live-structure="grotto01.map"]'),'catalog');
    q('[data-live-structure="grotto01.map"]').click();
    check(q('[data-v2="place-structure"]:enabled'),'workbench');
    q('[data-v2="place-structure"]').click();
    await inspect('grotto01.map',1,false);
    q('.dialog [data-action="close-dialog"]').click();
    check(!attempted&&!window.__CTW_ERRORS?.length,'no submit or script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e).slice(0,240);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
