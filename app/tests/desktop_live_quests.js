// Exercise the standalone live view, then an explicit comparison against a disk file.
(() => {
  'use strict';
  if (window!==window.top) return;
  const q=s=>document.querySelector(s), all=s=>Array.from(document.querySelectorAll(s));
  const result={ok:false,checks:0};
  const check=(ok,what)=>{if(!ok)throw Error(what);result.checks++;};
  async function wait(predicate,what){
    const start=performance.now();
    while(!predicate()){
      if(performance.now()-start>16000)throw Error(what+' '+(q('#ql-status')?.textContent||''));
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  }
  const fits=()=>['.dialog','.ql-actions','#ql-list'].every(k=>{
    const el=q(k);
    return el.scrollWidth<=el.clientWidth+1&&(k==='#ql-list'||el.scrollHeight<=el.clientHeight+1);
  });
  // The desktop harness stages isolated profiles. Pick a compatible grid from
  // that catalog, without treating its dimensions or timestamp as world identity.
  async function selectDiskWorld(invoke,live){
    const catalog=await invoke('get_save_manager_catalog',{});
    check(catalog?.ok&&Array.isArray(catalog.slots),catalog?.error||'save catalog');
    const files=[];
    for(const [index,slot] of catalog.slots.entries()){
      check(/(?:^|[\\/])source-\d+[\\/]saves[\\/]?$/i.test(slot.profile),'expected isolated save profile');
      for(const f of slot.files.filter(f=>/^game\d+\.sav$/i.test(f.name))){
        files.push({index,args:{profile:slot.profile,slot:slot.slot,file:f.name,size:f.size,modified_ms:f.modified_ms}});
      }
    }
    files.sort((a,b)=>b.args.modified_ms-a.args.modified_ms);
    for(const {index,args} of files){
      const grid=await invoke('get_offline_save_map',args);
      if(!grid?.ok||grid.width!==live.width||grid.height!==live.height) continue;
      check(grid.read_only===true&&Object.entries(args).every(([k,v])=>grid[k]===v)&&
        /^[0-9a-f]{64}$/.test(grid.sha256),'selected grid identity');
      return {index,args,sha256:grid.sha256};
    }
    throw Error('No isolated save matches '+live.width+' × '+live.height+' ('+files.length+' checked)');
  }

  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'init');
    const invoke=window.__TAURI__.core.invoke;
    const connection=await invoke('connection_status',{});
    const build=connection?.build??connection?.read_only_build;
    check(connection?.connected&&Number.isSafeInteger(connection.pid)&&connection.pid>0&&
      [27408575,27501645,27594712].includes(build),'unsupported live connection: '+build);
    const sameConnection=value=>value?.pid===connection.pid&&value.build===build;
    window.navigate('tools','data');
    await window.CTWLive.refresh();
    await wait(()=>q('#main [data-world-diag]:enabled'),'local data');
    q('#main [data-world-diag]').click();
    await wait(()=>q('[data-quest-log="live"]'),'definitions');
    check(!q('#quest-log')&&!!q('[data-quest-log="definitions"]'),'explicit selection');
    q('[data-quest-log="live"]').click();
    await wait(()=>q('#ql-load:enabled'),'live snapshot');
    const data=await invoke('get_live_quest_log',{});
    check(data?.ok&&data.live&&data.read_only&&data.reward_claimed===null&&sameConnection(data),data?.error||'live source');
    const j=data.journal;
    check(!q('.ql-views').hidden && q('#ql-status').title.includes('PID '+data.pid)&&
      q('#ql-status').title.includes('Steam '+build),'connection: '+q('#ql-status').textContent);
    check(j.count===j.rows.length&&j.listed===j.rows.filter(r=>r.listed).length&&
      j.pending===j.rows.filter(r=>r.pending_position!==null).length&&
      j.technology===j.evidence.linked+j.evidence.unresolved,'live journal totals');
    check(!q('#ql-slot,#ql-world,[data-ql-tab="compare"]')&&q('#ql-world-info').textContent.includes(data.width+' × '+data.height),'no fallback');
    check(j.listed===all('#ql-list summary').length&&!q('#ql-list [open]')&&fits(),'initial list');
    const tab=mode=>q('[data-ql-tab="'+mode+'"]').click();
    for(const [mode,rows] of Object.entries({
      listed:j.rows.filter(r=>r.listed),
      pending:j.rows.filter(r=>r.pending_position).sort((a,b)=>a.pending_position-b.pending_position),
      other:j.rows.filter(r=>!r.listed&&!r.pending_position)
    })){
      tab(mode);
      const details=all('#ql-list details');
      check(details.length===rows.length&&fits()&&!q('#ql-list [open]'),mode);
      for(const [i,row] of rows.entries()){
        const detail=details[i];
        const text=detail.textContent;
        check(text.includes(row.id)&&text.includes('完成标记 '+(row.marked_done?'有':'无'))&&
              text.includes('已读标记 '+(row.marked_read?'有':'无')),mode+' '+row.id);
        check(row.source!=='technology'||(row.research?.status==='matched'?
          detail.querySelector('summary').textContent.includes('科技表 · '):
          detail.querySelector('summary').textContent.includes('研究待核对')),row.id+' research');
        if(row.requirements.some(r=>r.tunnel)){
          check(text.includes('连续目标')&&text.includes('横向最长'),'tunnel');
        }
        if(row.requirements.some(r=>r.kind==='kill'&&r.targets?.length)){
          check(text.includes('仅本任务条件'),'kill');
        }
      }
      if(rows.length){
        details[0].querySelector('summary').click();
        check(details[0].open&&fits(),'expanded '+mode);
      }
    }
    tab('details');
    check(all('#ql-list details').filter(d=>d.textContent.includes('科技表 · ')).length===j.evidence.linked,'matched');
    check(all('#ql-list details').filter(d=>d.textContent.includes('研究待核对')).length===j.evidence.unresolved,'unresolved');
    tab('listed');
    if(j.listed){
      q('#ql-find').value=j.rows[0].id;
      q('#ql-find').dispatchEvent(new Event('input'));
      check(all('#ql-list summary').length>=1&&!q('#ql-list [open]'),'search');
    }
    q('#ql-load').click();
    await wait(()=>q('#ql-load:enabled'),'refresh');
    check(!q('#ql-find').value&&!q('.ql-views').hidden,'refreshed');
    q('#ql-back').click();
    await wait(()=>q('#quest-browser [data-quest-log="live"]'),'back');
    check(!q('#quest-log')&&!window.__CTW_ERRORS?.length,'closed');
    q('.dialog-head [data-action="close-dialog"]').click();
    window.navigate('world');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-world-fields]'),'world shortcut');
    check(!q('#world-fields'),'no auto read');
    q('[data-world-fields]').click();
    await wait(()=>q('#wf-refresh:enabled'),'load live events');
    const board=await invoke('get_live_world_fields',{});
    check(board.ok&&board.live&&board.read_only&&sameConnection(board)&&board.signature===data.signature,
      board.error||'world identity');
    check(!q('#wf-view').hidden&&all('.wf-row').length===board.fields.count,'live world fields: '+q('#wf-status')?.textContent);
    if (build===27594712) {
      result.nativeChanges=board.fields.changed_count;
      check(Number.isInteger(result.nativeChanges)&&all('[data-wf-native]').length===result.nativeChanges &&
        q('#wf-status').textContent.includes('游戏标记变更 '+result.nativeChanges+' 项'),'live change markers');
    }
    q('[data-wf-group="unset"]').click();
    check(all('.wf-row').length===board.fields.unset,'live unset');
    q('#wf-refresh').click();
    await wait(()=>q('#wf-refresh:enabled'),'refresh events');
    check(!q('#wf-view').hidden&&!q('[data-wf-group="changed"]'),'no disk mixing');
    q('.dialog-head [data-action="close-dialog"]').click();
    window.navigate('saves');
    await window.CTWLive.refresh();
    const {index,args:file,sha256}=await selectDiskWorld(invoke,data);
    await wait(()=>q('[data-live-slot="'+index+'"]'),'disk list');
    q('[data-live-slot="'+index+'"]').click();
    await wait(()=>q('[data-quest-log="slot"]:enabled'),'disk journal');
    q('[data-quest-log="slot"]').click();
    await wait(()=>q('#ql-slot:enabled')&&q('#ql-load:enabled'),'disk world options');
    check(q('#ql-slot').selectedOptions[0]?.title===file.profile,'disk profile');
    const world=q('#ql-world');
    const option=Array.from(world.options).find(o=>o.textContent===file.file);
    check(!!option,'selected world is missing');
    if(world.value!==option.value){
      world.value=option.value;
      world.dispatchEvent(new Event('change',{bubbles:true}));
      check(q('#ql-pair').hidden,'old journal cleared');
      q('#ql-load').click();
    }
    await wait(()=>q('#ql-pair:not([hidden]):enabled'),'loaded disk');
    const disk=await invoke('get_save_quest_log',file);
    check(disk.ok&&disk.read_only&&disk.live===false&&disk.sha256===sha256&&
      Object.entries(file).every(([k,v])=>disk[k]===v)&&q('#ql-status').title.includes(sha256)&&
      disk.file===world.selectedOptions[0].textContent,disk.error||'disk selection');
    const source={...file,sha256};
    check(q('#ql-match').hidden&&!q('#qc-rows'),'explicit compare only');
    q('#ql-pair').click();
    check(q('#ql-pair').disabled&&q('#ql-load').disabled,'pending comparison');
    await wait(()=>!q('#ql-pair').disabled,'disk/live comparison');
    check(!q('#ql-match').hidden&&q('.ql-views').hidden,'comparison visible '+q('#ql-status').textContent);
    check(q('#ql-status').title.includes(source.sha256)&&q('#ql-status').title.includes('PID '+data.pid),'source identity');
    check(q('#qc-note').textContent.includes('任务栏')&&q('#ql-hint').textContent.includes('不能确认来源'),'task limits');
    check(q('#ql-match').scrollWidth<=q('#ql-match').clientWidth+1,'comparison fit');
    q('[data-qc="tech"]').click();
    check(q('#qc-note').textContent.includes('可比'),'research note');
    q('[data-qc="fields"]').click();
    check(q('#qc-note').textContent.includes('世界事件'),'field view '+q('#qc-note').textContent);
    const args={source,pid:connection.pid,build};
    const delta=await invoke('compare_live_save_quests',args);
    check(delta.ok&&delta.read_only&&delta.live&&delta.same_world_confirmed===false&&delta.reward_claimed===null,'read-only report '+delta.error);
    check(Object.entries(source).every(([k,v])=>delta.source[k]===v)&&sameConnection(delta)&&
      delta.signature===data.signature&&delta.width===data.width&&delta.height===data.height,'report identity');
    check(delta.quests.ok&&delta.quests.before===disk.journal.listed&&delta.before_count===disk.journal.count,'before journal');
    check(Number.isSafeInteger(delta.after_count)&&delta.after_count>=0&&
      Number.isSafeInteger(delta.quests.after)&&delta.quests.after>=0&&delta.quests.after<=delta.after_count,'after journal');
    check(delta.fields.ok&&delta.fields.before===disk.fields.count,'before fields');
    result.comparison={tasks:delta.quests.changes.length,linked:delta.research.compared,technology:delta.research.changes.length,
      unresolved:delta.research.unresolved.length,fields:delta.fields.changes.length};
    const otherBuild=build===27594712?27501645:27594712;
    for(const bad of [{...args,pid:data.pid+1},{...args,build:otherBuild},{...args,build:27594713},
        {...args,source:{...source,sha256:'0'.repeat(64)}},{...args,source:{...source,size:source.size+1}}]){
      const stale=await invoke('compare_live_save_quests',bad);
      check(!stale.ok&&stale.read_only&&!stale.quests&&!stale.fields,'stale request');
    }
    const end=await invoke('connection_status',{});
    check(end?.connected&&end.pid===connection.pid&&(end.build??end.read_only_build)===build,'connection changed during test');
    q('#ql-pair').click();
    check(q('#ql-match').hidden&&!q('.ql-views').hidden&&!q('#qc-rows')&&q('#ql-status').title.includes(source.sha256),'back to disk');
    check(!window.__CTW_ERRORS?.length,'disk/live frontend');
    Object.assign(result,{fields:board.fields.count,unset:board.fields.unset,ok:true,pid:data.pid,build:data.build,rows:j.count,listed:j.listed,
      pending:j.pending,matched:j.known,tech:j.technology,...j.evidence});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,280);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
