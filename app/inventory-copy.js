// One editor for an explicit save selection or a set of checked live IDs.
// Live quantities are for comparison only. Everything starts from disk.
(() => {
  'use strict';
  const MAX=2000000000, PAGE=40, HISTORY=128, FORMAT='ctw-inventory-copy/1';
  const valid=n=>Number.isSafeInteger(n) && n>=0 && n<=MAX;
  const hash=s=>typeof s==='string' && /^[0-9a-f]{64}$/.test(s);
  const idOf=s=>String(s).toLowerCase();
  const labelError=e=>String(e?.message||e);
  window.CTWSaveWorlds=slot=>(slot?.files||[]).filter(f=>/^game\d+\.sav$/i.test(f.name))
    .sort((a,b)=>a.name.localeCompare(b.name,'en',{numeric:true}));
  window.CTWInventoryCopy=({slot,sourceFile,sourceHash,requested=[],quick=null,initial='',slotLabel,invoke,dialog,integer,escape,isCurrent})=>{
    const fromLive=!slot;
    const filter=new Map(requested.map(r=>[idOf(r.id),r]));
    if(fromLive && (!filter.size || filter.size!==requested.length)) return;
    dialog(quick?(quick.all?'常用清单 · 整份转副本':'常用清单 · 所选转副本'):'编辑库存副本',`<section id="inventory-copy">
      <div class="ic-row"><label for="ic-source">存档</label><select id="ic-source" disabled><option value="">正在读取槽位…</option></select>
        <span id="ic-meta" class="help"></span><button class="btn soft" id="ic-refresh">重读</button>
        <button class="btn soft" id="ic-import">导入清单…</button><button class="btn soft" id="ic-transfer" title="将本次核对的库存清单留在本工具中，供同一世界的整合副本使用" hidden>暂存到整合</button><input type="file" accept=".json,application/json" id="ic-file" hidden></div>
      <div class="ic-row ic-actions"><input id="ic-search" type="search" placeholder="搜索名称或 ID" aria-label="搜索物品">
        <select id="ic-view" aria-label="筛选"><option value="all">${quick?'清单范围':fromLive?'勾选范围':'全部条目'}</option>
          <option value="picked">已选</option><option value="changed">有变化</option><option value="zero">原数量为零</option></select>
        <button class="btn soft" id="ic-pick">勾选筛选结果</button><button class="btn soft" id="ic-clear">清除选择</button>
        <span id="ic-selected"></span></div>
      <div class="ic-table"><table class="v2-table"><thead><tr><th><input type="checkbox" id="ic-all" aria-label="勾选本页"></th>
        <th>物品</th>${quick?'<th>清单目标</th>':fromLive?'<th>勾选时</th>':''}<th>存档</th><th>副本</th><th>变化量</th></tr></thead><tbody></tbody></table></div>
      <div class="ic-row ic-pager"><span id="ic-count" class="help"></span><button class="btn" id="ic-prev">上一页</button><button class="btn" id="ic-next">下一页</button></div>
      <div class="ic-row ic-tools"><select id="ic-mode" aria-label="数量处理方式"><option value="set">设为</option><option value="add">增加</option><option value="sub">减少</option><option value="min">至少保留</option><option value="reset">恢复原数</option></select>
        <input type="number" id="ic-qty" min="0" step="1" max="2000000000" placeholder="目标数量" aria-label="目标数量">
        <button class="btn soft" id="ic-apply">应用到已选</button>
        <button class="btn" id="ic-undo">撤销</button><button class="btn" id="ic-redo">重做</button><strong id="ic-changed"></strong></div>
      <div class="ic-row" id="ic-confirmation" hidden>
        <strong id="ic-summary"></strong><button class="btn" id="ic-decline">取消</button>
        <button class="btn primary" id="ic-accept">确认暂存全库</button>
      </div>
      <div class="ic-row ic-footer"><div><div role="status" id="ic-status"></div><div class="help">${quick?'按各自目标处理物品。“只补不足”保留多余库存。仅生成副本，不启用锁定。':'仅导出独立的 .sav 文件和差异清单，不改原档或本局库存。'}</div></div>
        <input id="ic-copy-file" type="file" accept=".sav" hidden>
        <label class="copy-keep" hidden title="同时保留这一份世界原档，自动保存后仍可复核。不会备份整个槽位。"><input id="ic-keep" type="checkbox">保留原档</label>
        <button class="btn" id="ic-verify" title="选取 .sav 文件，与当前预览和原档重新核对" disabled>核对副本</button>
        <button class="btn soft" id="ic-check">核对差异</button><button class="btn primary" id="ic-export" disabled>确认导出副本</button></div>
    </section>`);
    const host=document.getElementById('inventory-copy'),el=id=>host.querySelector('#ic-'+id);
    const table=host.querySelector('tbody'), current=()=>host.isConnected && isCurrent();
    let choices=[],rows=[],origin=null,selected=new Set(),history=[],future=[],visible=[],offset=0;
    let size=0,revision=null,working=false,view=[],required=0,pendingAll=null;
    if(quick) {
      for(const k of ['import','pick','clear','qty','all']) el(k).hidden=true;
      el('mode').replaceChildren(new Option('设为清单目标','set'),new Option('只补不足','min'));
      el('view').replaceChildren(...[['all','清单范围'],['short','原档不足'],['over','原档超额'],['equal','原档达标'],['missing','原档缺项'],['changed','有变化']].map(([k,t])=>new Option(t,k)));
      el('apply').textContent='套用清单目标';
    }
    const minimum=()=>quick&&el('mode').value==='min';
    const gap=r=>r.missing?'missing':r.before<filter.get(r.key).qty?'short':r.before>filter.get(r.key).qty?'over':'equal';
    const below=()=>rows.filter(r=>gap(r)==='short');
    function gapText(row){
      if(row.missing)return '缺少记录';
      const amount=filter.get(row.key).qty-row.before;
      return amount>0?'缺 '+integer(amount):amount<0?'多 '+integer(-amount):'已达标';
    }
    function quickSummary(){
      const lower=rows.filter(r=>r.before>filter.get(r.key).qty).length,short=below();
      const count=short.reduce((n,r)=>n+filter.get(r.key).qty-r.before,0);
      const msg=minimum()?(short.length?'需补 '+short.length+' 项，共 '+integer(count)+' 件':'均已达到目标')+
        '，保留 '+lower+' 项超出目标的库存。':
        (lower+short.length)+' 项与清单目标不同，'+lower+' 项会减少。请先核对存档与目标。';
      status('已匹配 '+rows.length+' 项，'+msg);
    }
    const status=(text,bad=false)=>{el('status').textContent=text;el('status').classList.toggle('gold',bad);};
    const changes=()=>rows.filter(r=>r.after!==r.before).map(({id,before,after})=>({id,before,after}));
    const impactFilters={
      held:['原档有库存',r=>r.before>0],raised:['数量增加',r=>r.after>r.before],
      activated:['从零新增',r=>!r.before&&r.after>0],lowered:['数量减少',r=>r.after<r.before],
      emptied:['本次归零',r=>r.before>0&&r.after===0],kept:['数量未变',r=>r.before===r.after]
    };
    for(const [id,[label]] of Object.entries(impactFilters))el('view').add(new Option(label,id));
    function impact(edits,reported){
      const counts={increased:0,decreased:0,activated:0,zeroed:0,added:0,removed:0,unchanged:origin.total-edits.length};
      for(const {before,after} of edits){
        if(after>before){counts.increased++;counts.added+=after-before;if(!before)counts.activated++;}
        if(after<before){counts.decreased++;counts.removed+=before-after;if(!after)counts.zeroed++;}
      }
      if(reported!==undefined&&Object.keys(counts).some(k=>reported?.[k]!==counts[k]))throw Error('库存回读的增减与预览不符。');
      return counts;
    }
    const selectedVisible=()=>visible.reduce((n,r)=>n+Number(selected.has(r.key)),0);
    const available=()=>origin && rows.length && !working && !required && !pendingAll;
    const resetReview=()=>{revision=null;};
    const total=()=>rows.reduce((n,r)=>n+Number(r.after!==r.before),0);
    const unpicked=()=>fromLive&&!quick?rows.filter(r=>r.after!==r.before&&!selected.has(r.key)):[];
    const scopeHint=list=>'草稿中有 '+list.length+' 项已取消勾选（'+list.slice(0,3).map(r=>r.id).join('、')+'）。请撤销或重新勾选后再核对。';
    function controls(){
      const disabled=!available(),delta=total(),outside=selected.size-selectedVisible();
      el('source').disabled=working||!fromLive||!choices.length||!!delta||!!pendingAll;
      el('refresh').disabled=working||!el('source').value||!!delta||!!pendingAll;
      el('import').disabled=disabled||!!delta||!!quick;
      host.querySelector('.ic-tools').hidden=!!pendingAll;
      el('confirmation').hidden=!pendingAll;
      el('view').disabled=el('search').disabled=working||!rows.length||!!pendingAll;
      el('check').textContent=delta?'核对 '+delta+' 项差异':'核对差异';
      host.querySelector('.ic-pager').hidden=visible.length<=PAGE;
      el('prev').disabled=working||!offset;
      el('next').disabled=working||offset+PAGE>=visible.length;
      el('all').disabled=disabled||!view.length||!!quick;
      const checked=view.filter(r=>selected.has(r.key)).length;
      el('all').checked=!!view.length && checked===view.length;
      el('all').indeterminate=!!checked && checked<view.length;
      el('pick').disabled=disabled||!visible.length;
      el('clear').disabled=disabled||!selected.size;
      el('mode').disabled=disabled||!!(quick&&delta);
      el('qty').disabled=disabled||el('mode').value==='reset';
      el('apply').disabled=disabled||!selected.size||!!(quick&&delta);
      if(quick){
        el('apply').textContent=minimum()?'补足清单缺口':'套用清单目标';
        if(minimum()?!below().length:!rows.some(r=>gap(r)!=='equal'))el('apply').disabled=true;
      }
      el('undo').disabled=disabled||!history.length;
      el('redo').disabled=disabled||!future.length;
      const excluded=unpicked();
      el('check').disabled=disabled||!delta||!!excluded.length;
      el('check').title=excluded.length?scopeHint(excluded):'';
      el('verify').disabled=disabled||!revision||!size;
      el('export').disabled=disabled||!revision||revision.published||!!excluded.length;
      el('keep').disabled=el('export').disabled;
      el('transfer').hidden=!revision?.doc||!window.CTWProjectPart;
      el('transfer').disabled=disabled||!revision?.doc||!!excluded.length;
      if(!working)el('keep').parentElement.hidden=!revision||revision.published;
      el('selected').textContent='已选 '+selected.size+' 项'+(outside?' · 筛选外 '+outside+' 项':'');
      el('changed').textContent='变更 '+delta+' 项';
      el('count').textContent=visible.length?`${offset+1}–${offset+view.length} / ${visible.length} 项`:'0 项';
      host.querySelectorAll('[data-ic-row]').forEach(node=>{node.disabled=disabled||!!quick;});
    }
    function paint(){
      const q=el('search').value.trim().toLowerCase(),mode=el('view').value;
      visible=rows.filter(r=>(!q||r.match.includes(q))&&
        (mode==='all'||(quick&&mode===gap(r))||(mode==='picked' && selected.has(r.key))||(mode==='changed' && r.before!==r.after)||(mode==='zero' && !r.before)||
          (!r.missing&&impactFilters[mode]?.[1](r))));
      offset=Math.min(offset,Math.max(0,Math.floor((visible.length-1)/PAGE)*PAGE));
      const next=visible.slice(offset,offset+PAGE);
      if (next[0]!==view[0]) table.closest('.ic-table').scrollTop=0;
      view=next;
      table.innerHTML=view.map((r,i)=>`<tr class="${r.before!==r.after?'ic-edit':''}">
          <td><input type="checkbox" data-ic-row="${i}" aria-label="选择${escape(r.title)}" ${selected.has(r.key)?'checked':''}></td>
          <td><b>${escape(r.title)}</b>${r.title===r.id?'':'<small>'+escape(r.id)+'</small>'}</td>
          ${fromLive?'<td>'+integer(filter.get(r.key).qty)+(quick&&filter.get(r.key).lock?'<small>锁定不套用</small>':'')+'</td>':''}
          <td>${r.missing?'—':integer(r.before)}${quick?'<small data-ic-gap="'+gap(r)+'">'+gapText(r)+'</small>':''}</td><td>${r.missing?'—':integer(r.after)}</td>
          <td>${r.after===r.before?'—':(r.after>r.before?'+':'')+integer(r.after-r.before)}</td></tr>`).join('')||
        `<tr><td class="empty-state" colspan="${fromLive?6:5}">${!origin?'请选择要编辑的存档槽位':'没有匹配的物品'}</td></tr>`;
      controls();
    }
    function ready(){
      if(!current()){if(host.isConnected) status('页面或本局已变化，请关闭并重新选择。',true);return false;}
      return available();
    }
    function edited(batch,text){
      if(!batch.length){status('此次操作没有改变任何数量');return;}
      for(const change of batch) change.row.after=change.next;
      history.push(batch);
      if(history.length>HISTORY) history.shift();
      future=[];resetReview();status(text);paint();
    }
    function travel(undo){
      if(!ready()) return;
      const batch=(undo?history:future).pop();
      if(!batch) return;
      for(const change of batch) change.row.after=undo?change.was:change.next;
      (undo?future:history).push(batch);
      resetReview();status((undo?'已撤销 ':'已重做 ')+batch.length+' 项');paint();
    }
    function apply(){
      if(!ready()||!selected.size) return;
      if(quick){
        if(total())return;
        const batch=rows.map(row=>{
          const goal=filter.get(row.key).qty;
          return {row,was:row.after,next:minimum()?Math.max(row.before,goal):goal};
        }).filter(c=>c.was!==c.next);
        const decrease=batch.filter(c=>c.next<c.was).length;
        edited(batch,minimum()?'已暂存 '+batch.length+' 项补货，其余库存不变。':
          '已暂存 '+batch.length+' 项目标，其中 '+decrease+' 项减少。锁定规则不套用。');
        return;
      }
      const mode=el('mode').value,n=Number(el('qty').value);
      if(mode!=='reset' && (!el('qty').value||!valid(n)||(['add','sub'].includes(mode)&&!n))) {
        return status('输入 0 至 20 亿的整数，增减量须大于 0。',true);
      }
      const batch=[];
      for(const row of rows){
        if(!selected.has(row.key)) continue;
        const was=row.after,next=({set:n,add:was+n,sub:was-n,min:Math.max(n,was),reset:row.before})[mode];
        if(!valid(next)) return status(row.id+' 的数量将越界，整批未应用。',true);
        if(next!==was) batch.push({row,was,next});
      }
      if(batch.length && selected.size===origin.total) {
        pendingAll=batch;
        const lower=batch.filter(c=>c.next<c.was).length;
        const empty=batch.filter(c=>c.next===0).length;
        el('summary').textContent=`全库 ${origin.total} 项，将更改 ${batch.length} 项，减少 ${lower} 项，归零 ${empty} 项。`;
        const i=impact(batch.map(c=>({before:c.was,after:c.next})));
        status(`包含筛选外库存。本步从零新增 ${i.activated} 项，增加 ${integer(i.added)} 件，减少 ${integer(i.removed)} 件。确认后只暂存到副本。`,true);
        controls();return;
      }
      edited(batch,'已在草稿中更新 '+batch.length+' 项。导出前需核对全部差异。');
    }
    el('decline').onclick=()=>{
      pendingAll=null;status('已取消全库暂存，保留原来的草稿。');controls();
    };
    el('accept').onclick=()=>{
      const batch=pendingAll;pendingAll=null;
      if (!batch || !ready()) {controls();return;}
      edited(batch,'已在副本中暂存全库变化 '+batch.length+' 项，可整批撤销。');
    };
    const matches=(doc,rows,source)=>doc?.format===FORMAT && doc.file===source.file &&
      doc.source_sha256===source.sha256 && hash(doc.copy_sha256) && doc.copy_sha256!==source.sha256 &&
      doc.changed===rows.length && doc.total===source.total && Array.isArray(doc.entries) && doc.entries.length===rows.length &&
      rows.every(({id,before,after},i)=>doc.entries[i]?.id===id && doc.entries[i]?.before===before && doc.entries[i]?.after===after);
    async function loadData(){
      if(working || total() || !current()) return;
      const chosen=choices[Number(el('source').value)-1];
      origin=null;history=[];future=[];rows=[];required=offset=0;selected.clear();resetReview();
      el('keep').checked=false;
      el('search').value='';el('view').value='all';el('meta').textContent='';
      if(!chosen){status('请选择一份磁盘存档。槽位不按当前游戏世界推断。');paint();return;}
      const {slot,profile,file}=chosen;
      working=true;status('读取库存和文件摘要…');paint();
      try{
        const data=await invoke('get_offline_save_data',{slot,profile,file,include_zero:true});
        if(!current()) return;
        if(!data?.ok) throw Error(data?.error||'存档读取失败');
        if(data.file!==file || sourceHash && data.sha256!==sourceHash) throw Error('所选世界文件或内容已变化，请回到离线存档重新读取。');
        if(data.slot!==slot || !hash(data.sha256) || !/^game\d+\.sav$/i.test(data.file) ||
          !Array.isArray(data.entries)||data.chain_length!==data.entries.length|| !data.chain_length||data.chain_length>10000) {
          throw Error('槽位、摘要或库存表不完整，无法编辑。');
        }
        const seen=new Set(),parsed=[];
        for(const entry of data.entries){
          const key=idOf(entry.id);
          if(!key || typeof entry.id!=='string' || entry.id.trim()!==entry.id || seen.has(key) || !valid(entry.quantity))
            throw Error('库存中有无效或重复条目 · '+(typeof entry.id==='string'&&entry.id||'第 '+(seen.size+1)+' 项'));
          seen.add(key);
          if(fromLive && !filter.has(key)) continue;
          const title=entry.title||entry.id;
          parsed.push({id:entry.id,title,key,match:(title+' '+key).toLowerCase(),before:entry.quantity,after:entry.quantity});
        }
        size=Number.isSafeInteger(data.size)&&data.size>0?data.size:0;
        origin={profile,slot,file:data.file,sha256:data.sha256,total:data.chain_length};
        el('meta').textContent=data.file+' · '+data.chain_length+' 项 · '+data.sha256.slice(0,8);
        rows=parsed;
        if(fromLive){
          const missing=requested.filter(o=>!seen.has(idOf(o.id)));
          required=missing.length;
          if(quick&&required){
            rows.push(...missing.map(({id})=>({id,title:id,key:idOf(id),match:idOf(id),missing:true,before:null,after:null})));
            el('view').value='missing';
          }
          if(required) return status('存档缺少 '+required+' 项（'+missing.slice(0,3).map(o=>o.id).join('、')+'），请换槽位或重选物品。',true);
          for(const row of rows) selected.add(row.key);
          const different=rows.filter(r=>r.before!==filter.get(r.key).qty).length;
          if(quick) quickSummary();
          else status('按物品 ID 匹配 '+rows.length+' 项，其中 '+different+' 项与本局数量不同。编辑以存档为准。');
        }else status('勾选要编辑的条目，可跨页选择。清除选择不会撤回已暂存的变更。');
      }catch(e){if(current()) status(labelError(e),true);}
      finally {working=false;if(host.isConnected) paint();}
    }
    async function importFile(file){
      if(!file||!ready()||total()||quick) return;
      working=true;controls();
      try{
        if(file.size>12*1024*1024) throw Error('清单不能超过 12 MB');
        const doc=JSON.parse(await file.text());
        if(!current()) return;
        if(!Array.isArray(doc?.entries)||!doc.entries.length||doc.entries.length>origin.total||
           !doc.entries.every(r=>r && typeof r.id==='string' && valid(r.before) && valid(r.after))||
           !matches(doc,doc.entries,origin)) throw Error('清单与这份存档不匹配');
        const byId=new Map(rows.map(r=>[r.id,r])),batch=[];
        for(const change of doc.entries){
          const row=byId.get(change.id);
          if(!row || change.before!==row.before || !valid(change.after) || change.after===row.before){
            throw Error('有重复、无效或选择范围以外的条目，未导入。');
          }
          byId.delete(change.id);
          batch.push({row,was:row.before,next:change.after});
        }
        // Verify the complete result against the actual file *before*
        // creating undo history. Redo must never revive an unchecked import.
        const {total:unused,...source}=origin;
        const changes=batch.map(({row,was,next})=>({id:row.id,before:was,after:next}));
        status('正在读取原文件并核对清单…');
        const check=await invoke('preview_inventory_copy',{source,changes});
        if(!current()) return;
        if(!check?.ok) throw Error(check?.error||'导入时无法读取原文件。');
        if(check.read_only!==true || check.verified_rollback!==true || !hash(check.revision) ||
           !matches(check.project,changes,origin) || check.project.copy_sha256!==doc.copy_sha256){
          throw Error('清单摘要或内容不一致，未导入。');
        }
        el('view').value='changed';el('search').value='';offset=0;
        el('qty').value='';el('mode').value='set';
        if(fromLive)selected=new Set(batch.map(c=>c.row.key));
        edited(batch,'已导入 '+batch.length+' 项，摘要相符。请核对差异后再导出。');
      }catch(e){if(current()) status(labelError(e),true);}
      finally{working=false;if(host.isConnected) controls();}
    }
    async function review(exporting,chosen=null){
      if(!ready() || (exporting && (!revision||revision.published)) || (chosen && !revision)) return;
      const edits=changes();
      if(!edits.length) return;
      const excluded=unpicked();
      if(excluded.length)return status(scopeHint(excluded),true);
      const {total:unused,...source}=origin;
      const args={source,changes:edits,...(quick?{quick:minimum()?{...quick,minimum:true}:quick}:{})},prior=revision;
      const keep=exporting&&el('keep').checked;
      if(keep)args.keep_original=true;
      working=true;revision=null;controls();
      status(chosen?'正在核对文件与原档…':exporting?'正在重新核对存档并导出…':'正在回读副本并验证回退…');
      try{
        if(chosen){
          try{await window.CTWCopyDigest(chosen,size,origin.sha256,prior.hash);}
          catch(e){revision=prior;throw e;}
          if(!current())return;
        }
        const result=exporting?await invoke('export_inventory_copy',{...args,revision:prior.key}):
          await invoke('preview_inventory_copy',args);
        if(!current()) return;
        if(!result?.ok) throw Error(result?.error||'副本核对失败');
        if(result.read_only!==true || result.verified_rollback!==true || !hash(result.revision)) throw Error('副本回读或回退未通过。');
        if(exporting){
          if(result.revision!==prior.key||result.source_sha256!==origin.sha256||result.copy_sha256!==prior.hash||
             result.changed!==edits.length || !window.CTWCopyFilesMatch(result,source.file,'inventory-project.json',keep))
            throw Error('导出结果与预览不一致，请核对目录。');
          revision={...prior,published:true};
          status('已导出 '+edits.length+' 项 · '+result.save_path+(keep?'（已保留原档，可从存档页复核）':'（清单在同一目录）'));
        }else{
          if(!matches(result.project,edits,origin)) {
            throw Error('差异或清单摘要不一致，请核对文件。');
          }
          const i=impact(edits,result.impact);
          if(chosen){
            if(prior.key!==result.revision||prior.hash!==result.project.copy_sha256)
              throw Error('原档、选择或清单已变化，请重新核对差异。');
            revision=prior;
            status(`已核对 ${chosen.name}，SHA-256 与当前 ${edits.length} 项库存变化一致。游戏加载未验证。`);
            return;
          }
          revision={key:result.revision,hash:result.project.copy_sha256,published:false,doc:result.project,quick:args.quick};
          el('view').value='changed';el('search').value='';offset=0;
          status('已复核 '+edits.length+' 项变化，另 '+i.unchanged+' 项未变。增加 '+i.increased+' 项（从零新增 '+i.activated+'），减少 '+i.decreased+' 项（归零 '+i.zeroed+'）。已验证可按原数量回退。');
        }
      }catch(e){if(current()) status(labelError(e),true);}
      finally{working=false;if(host.isConnected) paint();}
    }
    function selection(){
      const excluded=unpicked();
      if(excluded.length){revision=null;status(scopeHint(excluded),true);}
      else if(revision||el('status').textContent.startsWith('草稿中有 ')){revision=null;status('选择已变化，导出前请重新核对变更。');}
      paint();
    }
    el('source').onchange=loadData;
    el('refresh').onclick=loadData;
    el('search').oninput=el('view').onchange=()=>{offset=0;paint();};
    el('prev').onclick=()=>{offset=Math.max(0,offset-PAGE);paint();};
    el('next').onclick=()=>{offset+=PAGE;paint();};
    el('clear').onclick=()=>{if(ready()){selected.clear();selection();}};
    el('pick').onclick=()=>{if(ready()){for(const row of visible) selected.add(row.key);selection();}};
    el('all').onchange=e=>{
      if(!ready()) return;
      for(const row of view) e.target.checked?selected.add(row.key):selected.delete(row.key);
      selection();
    };
    table.onchange=e=>{
      if(!ready()||!e.target.matches('[data-ic-row]')) return;
      const r=view[Number(e.target.dataset.icRow)];
      if(!r) return;
      e.target.checked?selected.add(r.key):selected.delete(r.key);
      selection();
    };
    el('mode').onchange=el('qty').oninput=()=>{
      if(quick&&ready()&&!total()){
        future=[];resetReview();quickSummary();
      }
      if(revision){revision=null;status('数量输入已变化，请先应用再核对。');}
      controls();
    };
    el('apply').onclick=apply;
    el('undo').onclick=()=>travel(true);el('redo').onclick=()=>travel(false);
    el('transfer').onclick=()=>{
      if(!ready()||!revision?.doc||unpicked().length)return;
      try{status(window.CTWProjectPart(origin,'inventory',revision.doc,revision.quick));}
      catch(e){status(labelError(e),true);}
    };
    el('check').onclick=()=>review(false);el('export').onclick=()=>review(true);
    el('verify').onclick=()=>el('copy-file').click();
    el('copy-file').onchange=()=>{
      const file=el('copy-file').files?.[0];el('copy-file').value='';
      if(file)review(false,file);
    };
    el('import').onclick=()=>el('file').click();
    el('file').onchange=()=>{const file=el('file').files[0];el('file').value='';importFile(file);};
    el('qty').value=initial;
    async function start(){
      working=true;paint();
      try{
        if(fromLive){
          const catalog=await invoke('get_save_manager_catalog');
          if(!current()) return;
          if(!catalog?.ok || !Array.isArray(catalog.slots)) throw Error(catalog?.error||'槽位读取失败');
          choices=catalog.slots.filter(s=>s.profile&&s.slot).flatMap(s=>window.CTWSaveWorlds(s)
            .map(f=>({...s,file:f.name,modified_ms:f.modified_ms||s.modified_ms})));
        }else choices=[{...slot,file:sourceFile}];
        const source=el('source');
        source.replaceChildren(new Option(choices.length?'请选择存档槽位':'没有可读的存档',''));
        choices.forEach((row,i)=>{
          const stamp=row.modified_ms?' · '+new Date(row.modified_ms).toLocaleString():'';
          const item=new Option(slotLabel(row)+' · '+row.file+stamp,String(i+1));
          item.title=row.profile;source.add(item);
        });
        if(!choices.length) throw Error('没有可用的存档文件');
        if(slot) source.value='1';
        working=false;
        await loadData();
      }catch(e){
        if(current()){working=false;status(labelError(e),true);controls();}
      }
    }
    start();
  };
})();
