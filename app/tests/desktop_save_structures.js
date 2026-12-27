// All disk files here are copies staged by the isolated WebView2 harness.
(() => {
  'use strict';
  if(window!==window.top)return;
  const result={ok:false,checks:0,worlds:0,objects:0,rooms:0,matched:0,near:0,anchors:0,layers:0,duplicates:0,outside:0,backups:0,pairs:0,baseline:0,roomProofs:0,pickedProofs:0,sharedProofs:0,copies:0,copyProofs:0,diffLayers:0,diffObjects:0,sharedFront:0,sharedInner:0,plainCaves:0,saved:0,imported:false,moving:0};
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const el=id=>q('#sr-'+id),saved=id=>q('#saved-'+id);
  const check=(ok,m)=>{if(!ok)throw Error(m);result.checks++;};
  const wait=async(fn,m)=>{
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>30000)throw Error(m+' '+(el('status')?.textContent||saved('hint')?.textContent));
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  };
  function change(node,value,action='change'){
    node.value=String(value);
    node.dispatchEvent(new Event(action,{bubbles:true}));
  }
  const tab=mode=>q('[data-sr-mode="'+mode+'"]');
  const mc=k=>q('#mc-'+k);
  async function rectangle(p,args){
    const field=k=>q('[data-area="'+k+'"]');
    check(!el('area').hidden&&!field('map')&&el('picks').hidden,'area starts idle');
    el('area').click();
    check(field('map')&&field('check').disabled&&field('add').disabled,'no automatic box or picks');
    const grid=field('map');
    const x=Number(field('left').max),y=Number(field('top').max);
    for(const [k,v] of [['left',x],['top',y],['right',0],['bottom',0]])change(field(k),v,'input');
    const selected=p.objects.filter(o=>o.on_map);
    if(!selected.length||selected.length>512){
      check(field('check').disabled,'oversize or empty selections cannot be applied');
      field('close').click();
      return;
    }
    const area={left:0,top:0,right:x,bottom:y};
    const expected=await window.__TAURI__.core.invoke('review_saved_object_area',{source:args,area,visible:selected.map(o=>o.serial)});
    check(expected.inside===selected.length&&!expected.can_delete&&!expected.ownership_confirmed&&
      expected.read_only&&expected.rows.every(([n],i)=>n===selected[i].serial),'table order and scope');
    field('check').click();
    await wait(()=>!field('check').disabled,'review selected objects');
    const eligible=expected.rows.filter(v=>v[1]==='ready').map(v=>v[0]);
    check(!q('[data-sr-pick]:checked')&&field('rows').children.length===selected.length&&fit(),field('note').textContent);
    check(field('add').disabled===!eligible.length,'explicit action after review');
    check(all('[data-area-pick]').map(b=>+b.dataset.areaPick).join()===eligible.join(),'only verified rows are selectable');
    if(!result.areaActions&&eligible.length>=2){
      const [a,b]=eligible.map(id=>p.objects.find(o=>o.serial===id));
      const index=p.objects.indexOf(a);
      const narrow=async()=>{
        el('area').click();
        for(const [k,v] of [['left',a.col],['top',a.row],['right',a.col],['bottom',a.row]])change(field(k),v,'input');
        check(field('copy').hidden&&field('remove').hidden&&el('picks').hidden,'no stale actions');
        field('check').click();
        await wait(()=>!field('check').disabled,'single cell');
        check(all('[data-area-pick]').length===1&&+q('[data-area-pick]').dataset.areaPick===a.serial,field('note').innerText);
      };
      field('close').click();
      q('[data-sr-pick="'+p.objects.indexOf(b)+'"]').click();
      await narrow();
      const box=q('[data-area-pick]');
      box.click();
      check(field('copy').disabled&&field('remove').disabled&&field('add').disabled,'no implicit targets');
      box.click();
      check(field('note').textContent.includes('另有 1 条')&&fit(),'old selection excluded');
      field('copy').click();
      check(all('[data-sr-pick]:checked').length===1&&q('[data-sr-pick="'+index+'"]:checked')&&
        !el('left').value&&!el('top').value&&el('copy').disabled&&!el('copy-proof'),'area only, blank destination');
      change(el('left'),b.col,'input');change(el('top'),b.row,'input');
      check(el('copy').disabled&&el('copy-result').textContent.includes('#'+b.serial),'unselected anchor blocks placement');
      el('nearest').click();el('copy').click();
      await wait(()=>!el('copy').disabled,'area copy');
      check(all('#sr-copy-proof [data-sr-locate]').length===1&&el('layout-trial')&&fit(),el('foot').textContent);
      el('discard').click();
      q('[data-sr-pick="'+p.objects.indexOf(b)+'"]').click();
      await narrow();
      field('remove').click();
      await wait(()=>!el('try').disabled,'area removal');
      check(all('#sr-proof [data-sr-object]').length===1&&q('#sr-proof [data-sr-object="'+index+'"]')&&
        el('whole-trial')&&+q('#sr-proof .sr-stats span:nth-child(2) b').textContent===p.objects.length-1,el('foot').textContent);
      check(q('#sr-proof .sr-stats b').innerText==='1'&&fit(),'one removed, original layers kept');
      result.areaActions={picked:a.serial,outside:b.serial,retained:p.objects.length-1};
      el('discard').click();
      return rectangle(p,args);
    }
    if(eligible.length){
      field('add').click();
      const actual=all('[data-sr-pick]:checked').map(box=>p.objects[+box.dataset.srPick]);
      check(!grid.isConnected&&el('filter').value==='picked'&&actual.length===eligible.length&&
        actual.every(o=>eligible.includes(o.serial)&&o.on_map&&!o.moving&&o.at_cell===1&&o.rooms.length<=1),'only unique free records');
      check(el('copy').disabled&&!el('proof')&&!el('copy-proof')&&fit(),'selection only');
      if(!result.areaRehearsed){
        el('try').click();
        await wait(()=>!el('try').disabled,'rehearse explicit records');
        check(el('proof')&&fit(),el('foot').textContent);
        result.areaRehearsed=actual.length;
      }
      el('discard').click();
      check(el('picks').hidden&&!el('proof')&&el('filter').value==='','clear selection');
    } else field('close').click();
    result.areaWorlds=(result.areaWorlds||0)+1;
    result.areaKept=(result.areaKept||0)+selected.length-eligible.length;
    result.areaEligible=(result.areaEligible||0)+eligible.length;
  }
  async function intersectionDraft(room,args,section,boxes){
    const toggle=el('joint-cross'),view=el('cross-view'),checkBtn=el('joint-check'),save=el('joint-save');
    const plain=el('layers-note').textContent;
    check(!toggle.checked&&!view.open&&!view.querySelector('canvas'),'overlap separation starts off');
    section.querySelector('summary').click();
    view.querySelector('summary').click();
    await wait(()=>view.querySelector('canvas'),'two-template diagram');
    check(view.querySelector('small').textContent.includes('内层')&&fit(),'two sides stay distinct');
    view.querySelector('summary').click();
    toggle.click();
    check(!boxes.some(b=>b.checked)&&checkBtn.disabled&&save.disabled,'diagram never auto-selects');
    const selected=boxes.filter(b=>!b.disabled);
    if(selected.length&&!result.intersection){
      if(selected.length>1){
        el('joint-all').click();
        check(boxes.every(b=>b.checked===!b.disabled),'only eligible records are selected');
        el('joint-all').click();
        check(boxes.every(b=>!b.checked),'clear all eligible records');
      }
      selected.forEach(b=>b.click());
      check(!checkBtn.disabled&&plain===el('layers-note').textContent,'standalone map stays protected');
      checkBtn.click();
      await wait(()=>!checkBtn.disabled,'two-template preview');
      check(!save.disabled&&el('joint-note').textContent.includes('已逐字节回退'),el('joint-note').textContent);
      check(!el('coverage').hidden&&!el('coverage').open,'joint coverage starts collapsed');
      el('coverage').querySelector('summary').click();
      await wait(()=>el('coverage').querySelector('canvas'),'coverage diagram');
      check(el('coverage').textContent.includes('含紧邻外圈')&&el('coverage').textContent.includes('左半前景')&&fit(),'visible preserved layers');
      toggle.click();
      check(save.disabled&&checkBtn.disabled&&!boxes.some(b=>b.checked)&&el('coverage').hidden&&!el('coverage').querySelector('canvas'),'discard old preview and picks on change');
      toggle.click();
      selected.forEach(b=>b.click());
      checkBtn.click();
      await wait(()=>!checkBtn.disabled,'repeat two-template preview');
      check(!save.disabled&&!el('joint-keep').checked&&fit(),'export requires explicit action');
      el('joint-keep').click();
      save.click();
      await wait(()=>!checkBtn.disabled,'two-template export');
      check(save.disabled&&el('joint-note').textContent.includes('已保留原档'),el('joint-note').textContent);
      result.intersection={key:room.template_key,sha:args.sha256,serials:selected.map(b=>Number(b.dataset.srJoint))};
    }
    toggle.click();
    section.querySelector('summary').click();
  }
  async function pairedDraft(room,report,args){
    const section=el('picked-room'),boxes=all('[data-sr-joint]');
    check(section&&!section.open&&boxes.length===room.anchors.length,'paired document is collapsed');
    check(boxes.every(v=>!v.checked)&&el('joint-check').disabled&&el('joint-save').disabled,'no implicit selection');
    const candidates=room.anchors.map(i=>report.objects[i]);
    check(candidates.every((o,i)=>o.serial===+boxes[i].dataset.srJoint&&(o.rooms.length<=1||boxes[i].disabled)),'overlap veto');
    if(el('joint-cross'))await intersectionDraft(room,args,section,boxes);
    if(result.paired)return;
    const available=boxes.filter((b,i)=>{
      const o=candidates[i],bits=room.template.layers[o.row-room.bounds.row][o.col-room.bounds.col];
      return !b.disabled&&bits!=='0'&&o.at_cell===1;
    });
    if(!available.length)return;
    section.querySelector('summary').click();
    const chosen=available[0];
    chosen.click();
    check(fit()&&!el('joint-check').disabled&&el('joint-save').disabled,'selected room record');
    change(el('scope'),'front');
    check(el('joint-save').disabled,'layer reset');
    change(el('scope'),'both');
    el('joint-check').click();
    await wait(()=>!el('joint-check').disabled,'paired preview');
    check(!el('joint-save').disabled&&el('joint-note').textContent.includes('已逐字节回退'),el('joint-note').textContent);
    const coverage=el('coverage');
    check(!coverage.hidden&&!coverage.open&&!coverage.querySelector('canvas'),'no automatic drawing');
    coverage.querySelector('summary').click();
    await wait(()=>coverage.querySelector('canvas'),'coverage diagram');
    const canvas=coverage.querySelector('canvas'),link=coverage.querySelector('button');
    check(coverage.innerText.includes('保留同格另一层')&&link.dataset.srLocate&&fit(),'retention summary');
    const before=link.dataset.srLocate;
    canvas.dispatchEvent(new KeyboardEvent('keydown',{key:+before.split(',')[0]===room.bounds.col?'ArrowRight':'ArrowLeft',bubbles:true}));
    check(link.dataset.srLocate!==before&&coverage.querySelector('small').innerText.includes('内层'),'inspect another tile');
    result.coverage=coverage.querySelector('summary').textContent;
    chosen.click();
    check(el('joint-check').disabled&&el('joint-save').disabled&&coverage.hidden&&!coverage.querySelector('canvas'),'dropping an anchor invalidates proof');
    chosen.click();
    el('joint-check').click();
    await wait(()=>!el('joint-check').disabled,'paired preview again');
    check(!el('joint-keep').checked&&!el('joint-save').disabled,'paired export opt-in');
    el('joint-keep').click();
    el('joint-save').click();
    await wait(()=>!el('joint-check').disabled,'paired export');
    check(el('joint-save').disabled&&el('joint-note').textContent.includes('已保留原档')&&fit(),el('joint-note').textContent);
    result.paired={key:room.template_key,sha:args.sha256,serial:Number(chosen.dataset.srJoint)};
    section.querySelector('summary').click();
  }
  async function layerDraft(r,p,args){
    check(el('layers-copy')&&el('anchor-list')&&!mc('return'),'manual actions');
    el('anchor-list').click();
    const indices=all('#sr-list [data-sr-pick]').map(n=>Number(n.dataset.srPick)).sort((a,b)=>a-b);
    check(el('filter').value==='room-'+r.index&&indices.length===r.anchors.length&&
      indices.every((v,i)=>r.anchors[i]===v)&&!q('[data-sr-pick]:checked'),'anchor-only list without auto picks');
    const pick=q('#sr-list [data-sr-pick]');
    const k=pick.dataset.srPick;pick.click();
    tab('rooms').click();change(el('filter'),'matched');
    q('#sr-list [data-sr-room="'+r.index+'"]').click();
    el('room-try').click();
    await wait(()=>el('proof'),'second rehearsal');
    for(const scope of ['front','inner','both']){
      change(el('scope'),scope);
      check(!mc('return')&&el('layers-note').textContent.includes('独立对象全部保留'),'scope selection');
    }
    if(el('layers-copy').disabled){
      tab('objects').click();el('discard').click();tab('rooms').click();return false;
    }
    const msg=el('layers-note').textContent;
    el('layers-copy').click();
    await wait(()=>mc('status')&&(mc('status').dataset.state==='error'||!mc('undo').disabled),'draft');
    check(!mc('save').disabled&&mc('history').innerText.includes('匹配轮廓')&&mc('history').innerText.includes(r.template.file),mc('status').textContent);
    check(mc('pan').getAttribute('aria-pressed')==='true'&&mc('add').disabled&&
      ['left','right','top','bottom'].every(n=>mc(n).value===''),'no rectangular selection');
    check(mc('status').innerText.includes('未确认结构归属')&&mc('steps').innerText==='操作记录 · 1','grouped');
    const totals=mc('totals').innerText,grid=mc('history').innerText;
    const expected=await window.__TAURI__.core.invoke('preview_room_layer_copy',
      {source:args,template_key:r.template_key,scope:'both'});
    const s=expected.outline.selection;
    check(s.anchors_kept===r.anchors.length&&s.registration===r.index&&s.unselected===0&&expected.outline.objects_edited===0,'evidence');
    // Overlap has priority. When both anchors fall inside that overlap,
    // there are no extra occupied layers and the zero clause is omitted.
    const expectedNote='仅地图副本 · 清空 '+(s.front+s.inner)+' 层'+
      (s.overlap?'，跳过重叠 '+s.overlap+' 层':'')+(s.occupied?'，保留固定对象所在格 '+s.occupied+' 层':'')+'。独立对象全部保留。';
    check(msg===expectedNote&&totals.includes('前景 '+s.front+' · 内层 '+s.inner),'totals '+msg+' / '+totals+' / '+expectedNote);
    check(!!mc('return')&&q('.dialog').scrollHeight<=q('.dialog').clientHeight+1,'fit');
    mc('undo').click();await wait(()=>!mc('redo').disabled,'undo');
    check(mc('save').disabled&&mc('undo').disabled&&mc('totals').innerText.includes('净变化 0 格'),'one undo');
    mc('redo').click();await wait(()=>!mc('undo').disabled,'redo');
    check(mc('history').innerText===grid&&mc('totals').innerText===totals,'one redo');
    mc('save').click();check(!mc('confirm').hidden&&mc('status').textContent.includes('匹配轮廓'),'confirmation');
    mc('confirm').click();await wait(()=>mc('status').dataset.state==='success'||mc('status').dataset.state==='error','publish');
    check(mc('status').dataset.state==='success',mc('status').textContent);
    result.layerCopy={sha:args.sha256,key:r.template_key,hash:expected.project.candidate_sha256,cells:expected.project.cells,
      front:s.front,inner:s.inner,overlap:s.overlap,occupied:s.occupied,anchors:s.anchors_kept};
    const reload=doc=>{
      const input=mc('file'),dt=new DataTransfer();
      dt.items.add(new File([JSON.stringify(doc)],'map-project.json',{type:'application/json'}));
      input.files=dt.files;input.dispatchEvent(new Event('change',{bubbles:true}));
    };
    const original=expected.project;
    check(original.room_source.template_key===r.template_key&&original.room_source.scope==='both','room key in exported plan');
    reload({...original,room_source:{...original.room_source,scope:'inner'}});
    await wait(()=>mc('status').dataset.state==='error','scope must match strokes');
    check(mc('history').innerText===grid&&mc('totals').innerText===totals&&!mc('save').disabled,'bad room source preserves the draft');
    reload(original);
    await wait(()=>mc('status').textContent.includes('草稿已载入'),'room draft reload');
    check(mc('history').innerText===grid&&mc('totals').innerText===totals&&mc('status').textContent.includes('未确认结构归属'),'reloaded room label, counts and caveat');
    check(!mc('left').value&&!mc('right').value&&mc('pan').getAttribute('aria-pressed')==='true','still no rectangle');
    mc('return').click();await wait(()=>el('mask'),'return');
    check(el('filter').value==='matched'&&q('#sr-list [data-sr-room="'+r.index+'"].active'),'return selection');
    tab('objects').click();
    check(q('#sr-list [data-sr-pick="'+k+'"]').checked,'preserve manual picks on return');
    el('discard').click();tab('rooms').click();
    return true;
  }
  const fit=()=>['.dialog','#sr-main','#sr-detail','#sr-list'].every(key=>q(key).scrollWidth<=q(key).clientWidth+1)&&
    q('.dialog').scrollHeight<=q('.dialog').clientHeight+1;
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'startup');
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('saves','maps');
    await CTWLive.refresh();
    const catalog=await invoke('get_save_manager_catalog');
    await wait(()=>saved('slot')?.options.length===catalog.slots.length,'catalog');
    check(saved('structures').disabled,'review requires selected disk map');
    for(const [index,row] of catalog.slots.entries()){
      change(saved('slot'),index);
      const files=row.files.filter(v=>/^game\d+\.sav$/i.test(v.name));
      for(const f of files){
        change(saved('file'),f.name);
        check(!el('status')&&saved('structures').disabled,'stale selection');
        saved('load').click();
        await wait(()=>!saved('structures').disabled,'disk map');
        const args={profile:row.profile,slot:row.slot,file:f.name,size:f.size,modified_ms:f.modified_ms,sha256:saved('stamp').title};
        check(/^[0-9a-f]{64}$/.test(args.sha256),'source digest');
        if(!result.worlds){
          const stale=await invoke('get_save_structure_review',{...args,sha256:'0'.repeat(64)});
          check(!stale.ok&&stale.read_only&&!stale.live,'digest guard');
        }
        saved('structures').click();
        await wait(()=>el('main')&&(!el('main').hidden||el('status').classList.contains('gold')),'room data');
        check(!el('main').hidden,el('status').textContent);
        check(fit()&&el('status').title===args.sha256&&!el('mask'),'review layout and no automatic preview');
        const data=await invoke('get_save_structure_review',args);
        check(data.ok&&data.read_only&&!data.live&&data.can_delete===false&&!data.same_world_confirmed,'read scope');
        const p=data.report;
        check(all('#sr-list [data-sr-room]').length===p.rooms.length,'all registrations');
        check(el('baseline').hidden===(p.outside>0)&&!el('choose')&&!el('backup'),'on-demand comparisons');
        if(!result.baseline&&!p.outside){
          el('baseline').click();
          await wait(()=>!el('baseline').disabled,'baseline');
          check(el('foot').textContent.includes('已回读核验'),el('foot').textContent);
          result.baseline++;
        }
        for(const r of p.rooms){
          q('#sr-list [data-sr-room="'+r.index+'"]').click();
          if(r.state==='matched'){
            check(el('mask')&&all('#sr-detail [data-sr-object]').length===r.members.length,'matched members');
            check(el('point').textContent.includes('前景')&&el('point').textContent.includes('内层'),'two layers');
            check(fit(),'room overflow');
            result.anchors+=r.anchors.length;
            check(/^[a-f0-9]{64}$/.test(r.template_key)&&!!el('choose')===!p.outside,'matched only');
            check(el('room-try')&&!el('proof'),'room rehearsal requires click');
            el('room-try').click();
            await wait(()=>el('proof')||!el('room-try')?.disabled,'room record rehearsal');
            check(el('proof')&&fit(),el('foot').textContent);
            check(el('proof').textContent.includes('字节完全一致')&&el('foot').textContent.includes('未改动存档'),'room byte comparison');
            check(all('#sr-proof [data-sr-object]').filter(n=>r.anchors.includes(+n.dataset.srObject)).length===r.anchors.length,'exact anchors');
            check(!el('whole')&&!el('whole-export'),'room rehearsal never offers a file removal');
            const layers=q('#sr-proof [data-sr-layers]'),t=r.template;
            check(layers?.innerText.includes('保留 '+t.other_layers+' 层')&&layers.innerText.includes('前景 '+(t.front_only+t.both)+' 层')&&
              layers.innerText.includes('内层 '+(t.inner_only+t.both)+' 层'),'protected layers');
            check(layers.innerText.includes('无法确认归属')===r.anchors.some(i=>p.objects[i].rooms.length>1),'overlap evidence');
            layers.querySelector('summary').click();
            check(layers.innerText.includes('水位与探索')&&layers.innerText.includes('图层副本已回退')&&fit(),'grid rehearsal');
            const shared=q('[data-sr-shared]'),protectedRows=all('[data-diff-kind="shared"]');
            check(!!shared===!!protectedRows.length&&!shared?.open,'shared layer list initially closed');
            if(shared){
              shared.querySelector('summary').click();
              const seen=new Set();
              for(const node of protectedRows){
                const pos=node.dataset.srLocate,[x,y]=pos.split(',').map(Number);
                const bits=t.layers[y-r.bounds.row]?.[x-r.bounds.col];
                check(!seen.has(pos)&&(bits==='1'||bits==='2'),'layer coordinate');
                seen.add(pos);
                const keep=bits==='2'?'前景':'内层',remove=bits==='2'?'内层':'前景';
                check(node.innerText.includes('保留'+keep)&&node.innerText.includes('演练取出'+remove),'opposite side only');
                if(bits==='2')result.sharedFront++;else result.sharedInner++;
              }
              check(fit(),'shared layer fit');
            }
            result.roomProofs++;
            await pairedDraft(r,p,args);
            if(!result.layerCopy && r.anchors.some(i=>p.objects[i].rooms.length>1)){
              await layerDraft(r,p,args);
              q('#sr-list [data-sr-room="'+r.index+'"]').click();
            }else q('#sr-detail [data-sr-room]').click();
            check(el('mask')&&!el('proof'),'back from rehearsal');
            if(!p.outside){
              const old=data.backup;
              const usable=old.ok&&!old.outside&&old.modified_ms>0&&old.modified_ms<args.modified_ms&&old.sha256!==args.sha256;
              check(el('backup').disabled===!usable,'require earlier nonidentical backup');
              if(usable&&result.pairs<2){
                change(el('filter'),'matched');
                q('#sr-list [data-sr-room="'+r.index+'"]').click();
                el('backup').click();
                await wait(()=>q('.room-history[data-disk]')||(el('backup')&&!el('backup').disabled),'pair');
                const host=q('.room-history[data-disk]');
                check(host,el('foot')?.textContent||'no disk comparison');
                check(host.textContent.includes(r.template.file)&&host.textContent.includes('从空新增')&&
                  host.textContent.includes('不能证明结构归属')&&!q('[data-rf-choose]'),'disk results');
                const traces=q('.disk-records');
                check(traces&&!traces.open&&all('[data-disk-serial]').length===r.anchors.length,'collapsed serial evidence');
                traces.querySelector('summary').click();
                check(traces.open&&r.anchors.every(i=>q('[data-disk-serial="'+p.objects[i].serial+'"]')),'exact serials');
                q('[data-room-pair-export]').click();
                await wait(()=>!q('[data-room-pair-export]').disabled||q('[data-room-pair-note]').textContent.includes('已回放核验'),'pair export');
                check(q('[data-room-pair-note]').textContent.includes('已回放核验'),q('[data-room-pair-note]').textContent);
                q('[data-room-return]').click();
                await wait(()=>el('mask')||el('status')?.classList.contains('gold'),'return from pair');
                check(el('mask')&&el('filter').value==='matched'&&q('#sr-list [data-sr-room="'+r.index+'"].active'),'restore selection');
                change(el('filter'),'');
                result.pairs++;
              }
            }
          }else{
            check(!el('mask')&&!el('go')&&!el('choose')&&!el('backup')&&!el('room-try')&&!el('layers-copy'),'no estimated mask or comparison');
            if(r.state==='candidate'){
              check(all('.sr-candidate').length===r.candidates.length,'all suggestions');
              for(const [k,entry] of all('.sr-candidate').entries()){
                check(!entry.open,'candidate closed initially');
                check(!entry.querySelector('canvas'),'no drawing before opening the candidate');
                entry.querySelector('summary').click();
                const info=r.candidates[k],changes=info.differences;
                await wait(()=>entry.querySelector('.candidate-grid'),'candidate drawing');
                const graphic=entry.querySelector('.candidate-grid'),labels=entry.querySelector('.candidate-key');
                check(graphic.clientWidth>0&&graphic.clientHeight>0&&!el('layers-copy'),'display-only candidate');
                check(labels.textContent.includes('同格另有 '+info.shared_extras)&&labels.textContent.includes('留白另有 '+info.gap_extras)&&
                  labels.textContent.includes('有差异 '+changes.length),'separate layer counts');
                const note=entry.querySelector('.candidate-point small');
                if(changes.length){
                  const first=changes[0];
                  check(note.innerText.includes('('+first.col+', '+first.row+')')&&note.innerText.includes(
                    (first.layer==='inner'?'内层':'前景')+'差异'),'first differing side');
                }
                result.drawings=(result.drawings||0)+1;
                result.sameExtras=(result.sameExtras||0)+info.shared_extras;
                result.gapExtras=(result.gapExtras||0)+info.gap_extras;
                if(!info.object_review.expected){
                  check(!entry.innerText.includes('0 / 0')&&entry.innerText.includes('无固定锚点，仅核对图层'),'no anchor evidence');
                  if(r.kind===1&&/^grotto\d\d\.map$/.test(info.file))result.plainCaves++;
                }
                const positions=info.object_review.details.filter(d=>d.state!=='matched');
                const layer=[...entry.querySelectorAll('[data-diff-kind="layer"]')];
                const obj=[...entry.querySelectorAll('[data-diff-kind="object"]')];
                const coords=(list,expected)=>list.length===expected.length&&list.every((b,i)=>b.dataset.srLocate===expected[i].col+','+expected[i].row);
                check(coords(layer,changes)&&coords(obj,positions)&&fit(),'diagnostic locations');
                if(data.backup.ok)check(layer.every(b=>b.textContent.includes('备份')),'backup layer values');
                entry.querySelector('summary').click();
                await wait(()=>!entry.querySelector('canvas'),'release candidate diagram on collapse');
                result.diffLayers+=layer.length;result.diffObjects+=obj.length;
              }
            }
          }
        }
        check(el('load-plan').hidden,'load plan only for object view');
        if(!result.objectEntry&&p.objects.length>p.outside+p.moving){
          check(tab('rooms').getAttribute('aria-pressed')==='true'&&!el('area').hidden&&!q('[data-area="map"]'),'room entry');
          el('area').click();
          check(tab('objects').getAttribute('aria-pressed')==='true'&&!el('area').hidden&&!el('load-plan').hidden&&
            q('[data-area="map"]')&&q('[data-area="check"]').disabled&&fit(),'F061 direct area entry');
          q('[data-area="close"]').click();
          result.objectEntry=true;
        }else tab('objects').click();
        check(!el('load-plan').hidden&&!el('save-plan'),'no automatic export');
        if(!el('baseline').hidden){
          const a=el('load-plan').getBoundingClientRect(),b=el('baseline').getBoundingClientRect();
          check(a.top===b.top&&a.height===b.height&&a.right<b.left,'single action row');
        }
        if(!result.imported&&window.__diskPlan?.document.source_sha256===args.sha256){
          const value=window.__diskPlan;
          const input=el('plan-file');
          const upload=async(doc)=>{
            const dt=new DataTransfer();
            dt.items.add(new File([JSON.stringify(doc)],'save-object-plan.json'));
            input.files=dt.files;input.dispatchEvent(new Event('change',{bubbles:true}));
            await wait(()=>!el('load-plan').disabled,'read plan');
          };
          await upload({...value.document,executed:true});
          check(el('picks').hidden&&!el('proof')&&el('foot').textContent.includes('摘要'),'tamper guard');
          await upload(value.document);
          check(all('[data-sr-pick]:checked').length===1&&
            p.objects[+q('[data-sr-pick]:checked').dataset.srPick].serial===value.result.serials[0],el('foot').textContent);
          check(el('copy').disabled&&!el('proof')&&!el('copy-proof')&&!el('save-plan')&&fit(),'restore only the selection');
          el('discard').click();
          result.imported=true;
        }
        const savePlan=async()=>{
          const button=el('save-plan');
          check(button&&!button.disabled&&fit(),'plan export visible after proof');
          button.click();
          await wait(()=>!button.isConnected||!button.disabled||el('foot').textContent.includes('方案已回读'),'plan export');
          check(el('foot').textContent.includes('方案已回读')&&fit(),el('foot').textContent);
          result.saved++;
        };
        check(!el('mask')&&!q('#sr-list details[open]'),'object types collapsed');
        check(all('#sr-list [data-sr-object]').length===p.objects.length,'record count');
        check(el('picks').hidden&&all('[data-sr-pick]').length===p.objects.length-p.moving-p.outside,'no default or nonfixed selections');
        await rectangle(p,args);
        const candidates=p.objects.map((o,i)=>({...o,i})).filter(o=>o.on_map&&!o.moving).sort((a,b)=>b.same-a.same);
        const subset=candidates.slice(0,candidates[0]?.same>1?1:2);
        for(const o of subset)q('[data-sr-pick="'+o.i+'"]').click();
        check(!el('picks').hidden&&el('try').textContent.includes(String(subset.length)),'selection count');
        change(el('query'),'no_such_entry','input');
        check(!q('[data-sr-pick]')&&!el('picks').hidden,'retain filtered picks');
        check(el('copy').disabled&&!el('copy-proof'),'no default copy');
        const source=subset.slice().sort((a,b)=>a.i-b.i);
        const xmin=Math.min(...source.map(o=>o.col)),ymin=Math.min(...source.map(o=>o.row));
        const targets=(x,y)=>source.map(o=>[o.col-xmin+x,o.row-ymin+y]);
        const occupied=new Set(p.objects.map(o=>o.col+','+o.row));
        const origin=Array.from({length:data.width*data.height},(_,i)=>[i%data.width,Math.floor(i/data.width)])
          .find(([x,y])=>targets(x,y).every(([a,b])=>a<data.width&&b<data.height&&!occupied.has(a+','+b)));
        change(el('left'),xmin,'input');change(el('top'),ymin,'input');
        check(el('copy').disabled&&el('copy-result').textContent.includes('已有'),'occupied');
        const distinct=new Set(source.map(o=>o.col+','+o.row)).size===source.length;
        if(distinct&&origin){
          change(el('left'),origin[0],'input');change(el('top'),origin[1],'input');
          check(!el('copy').disabled,'copy requires free targets');
          el('copy').click();
          await wait(()=>el('copy-proof')||!el('copy').disabled,'copy selected records');
          const rows=all('#sr-copy-proof [data-sr-locate]');
          check(rows.length===source.length&&el('copy-proof')&&el('copy-proof').innerText.includes('逐字节还原'),el('foot').textContent);
          check(targets(...origin).every(([a,b],i)=>rows[i].dataset.srLocate===a+','+b&&rows[i].textContent.includes('#'+source[i].serial))&&fit(),'copy targets and fit');
          if(el('whole-rehearsal')&&!result.layoutSlot){
            const ss=k=>q('#ss-'+k),ready=async name=>{
              await wait(()=>ss('back')&&!ss('back').disabled,name);
              check(!ss('message').classList.contains('gold')&&fit(),name+' '+ss('message').textContent);
            };
            el('layout-trial').click();await ready('new copy layout');
            check(ss('next').textContent==='应用到布局'&&ss('working').textContent.endsWith('objects.json'),'separate layout');
            const digest=()=>q('#ss-table [data-focus] code').title,initial=digest();
            ss('next').click();await ready('add anchors');
            const changed=digest();
            check(changed!==initial&&changed!==args.sha256&&initial!==args.sha256,'only layout changed');
            ss('files').click();
            check(all('#ss-table tr').slice(1).every(tr=>tr.cells[2].firstChild.title===tr.cells[3].firstChild.title)&&
              q('#ss-table tr[data-focus] td').textContent==='objects.json','all world files unchanged');
            ss('list').click();await ready('open list');
            q('[data-session]').click();await ready('reopen');
            check(digest()===changed,'preserved layout');
            ss('inspect').click();await ready('reread source and layout');
            check(all('[data-layout-record]').length===source.length&&all('[data-layout-record]').every((tr,i)=>
              tr.cells[0].textContent==='#'+source[i].serial&&tr.cells[3].textContent===targets(...origin)[i].join(', ')),'same records and positions');
            q('#sc-back').click();
            ss('undo').click();await ready('undo layout');check(digest()===initial,'undo');
            ss('next').click();await ready('redo layout');check(digest()===changed,'redo');
            ss('restore').click();await ready('restore layout');check(digest()===initial,'restore');
            ss('back').click();check(el('layout-trial')&&!q('#ss-panel')&&fit(),'return to selection');
            result.layoutSlot=source.length;
          }
          await savePlan();
          result.copyProofs++;result.copies+=rows.length;
        }
        el('try').click();
        await wait(()=>el('proof')||!el('try').disabled,'manual record rehearsal');
        check(el('proof')&&fit()&&subset.every(o=>q('#sr-proof [data-sr-object="'+o.i+'"]')),el('foot').textContent);
        check(el('whole')&&fit(),'whole copy result present only on manual selections');
        if(el('whole-export')){
          check(el('whole-verify')&&el('proof').innerText.includes('整份存档逐字节还原通过'),'file rollback visible');
          if(!result.fullCopy){
            await window.checkTrialFlow({button:el('whole-trial'),host:q('#save-structures'),before:args.sha256,
              after:q('#sr-whole + details code').textContent,count:source.length,check,wait,fits:fit});
            check(!el('whole-keep').checked&&!el('whole-keep').disabled&&el('whole-keep').getClientRects().length===1,'manual original opt-in');
            el('whole-keep').click();
            el('whole-export').click();
            await wait(()=>!el('whole-verify').disabled,'whole-file export');
            check(el('foot').textContent.includes('已导出独立副本')&&el('foot').textContent.includes('已保留原档')&&el('whole-export').disabled,el('foot').textContent);
            el('whole-verify').click();
            await wait(()=>!el('whole-verify').disabled,'whole-file verify');
            check(el('foot').textContent.includes('已保留原档'),'verified object baseline');
            check(el('foot').textContent.includes('副本复核通过')&&fit(),el('foot').textContent);
            result.fullCopy={sha:args.sha256,ids:source.map(o=>o.serial),file:args.file,moving:p.moving};
          }
        }else{
          check(el('whole').innerText.includes('整批未导出')&&!el('whole-verify')&&!el('whole-trial'),'protected records cannot produce partial copies');
          result.protected=(result.protected||0)+1;
        }
        await savePlan();
        result.pickedProofs++;
        if(subset[0].same>1){
          check(el('proof').textContent.includes('同格保留')&&all('#sr-proof [data-sr-object]').length===subset[0].at_cell,'same-cell records untouched');
          result.sharedProofs++;
        }
        change(el('query'),'','input');
        check(all('[data-sr-pick]:checked').length===subset.length,'picks restored');
        el('discard').click();
        check(!q('[data-sr-pick]:checked')&&el('picks').hidden&&!el('proof'),'clear rehearsal');
        change(el('filter'),'same');
        check(all('#sr-list [data-sr-object]').length===p.objects.filter(o=>o.same>1).length,'coincident records');
        check(p.moving===p.objects.filter(o=>o.moving).length,'mobile records');
        if(p.moving){
          result.moving+=p.moving;
          change(el('filter'),'moving');
          check(all('#sr-list [data-sr-object]').length===p.moving&&!q('[data-sr-pick]'),'moving filter');
          q('#sr-list [data-sr-object]').click();
          check(el('detail').textContent.includes('不作为结构锚点')&&!q('#sr-detail [data-sr-room]'),'no ghost anchors');
        }
        change(el('filter'),'outside');
        check(all('#sr-list [data-sr-object]').length===p.outside,'outside records');
        if(p.outside){
          q('#sr-list [data-sr-object]').click();
          check(q('#sr-detail [data-sr-locate]').disabled,'outside position must not be clamped');
        }
        tab('changes').click();
        if(data.backup.ok){
          check(all('[data-sr-change]').length===data.backup.rows.length,'backup changes');
          result.backups++;
        }
        tab('objects').click();
        const j=p.objects.findIndex(o=>o.on_map);
        if(j>=0){
          const o=p.objects[j];
          change(el('query'),'#'+o.serial,'input');
          const btn=q('#sr-list [data-sr-object="'+j+'"]');
          check(btn&&btn.closest('details').open,'filter by file-local number');
          btn.click();
          check(el('detail').textContent.includes('#'+o.serial)&&fit(),'object details');
          q('#sr-detail [data-sr-locate]').click();
          check(!el('status')&&saved('cell').textContent.includes('('+o.col+', '+o.row+')'),'return to one cell');
        }else q('.dialog [data-action="close-dialog"]').click();
        result.worlds++;result.objects+=p.objects.length;result.rooms+=p.rooms.length;
        result.matched+=p.matches;result.near+=p.near;result.layers+=p.layers;
        result.duplicates+=p.duplicate_groups;result.outside+=p.outside;
      }
    }
    check(result.objectEntry&&result.areaActions&&result.areaWorlds>0&&result.areaRehearsed>0,'explicit selection from a checked area');
    check(!window.__CTW_ERRORS?.length,'uncaught errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.stack||e).slice(0,450);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
