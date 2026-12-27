// Saved dynamic resources are not resident cargo, terrain or placed objects.
// Recalculate the scope before displaying or publishing any file result.
(() => {
  'use strict';
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const valid=(n,max=100000)=>Number.isSafeInteger(n)&&n>=0&&n<=max;
  const quantity=n=>valid(n,2000000000);
  const text=s=>typeof s==='string'&&s.length>0;
  const code=s=>text(s)&&/^[-.\w]{1,127}$/.test(s);
  const file=s=>text(s)&&/^game\d+\.sav$/i.test(s);
  const demand=(v,m='所选世界或地面记录不一致，请重新读取。')=>{if(!v)throw Error(m);};
  const response=r=>demand(r?.ok===true&&r.read_only===true,r?.error||'未能核对收集副本。');
  const identity=(a,b)=>a&&b&&['file','sha256','slot','profile'].every(k=>a[k]===b[k]);

  function inspect(data){
    const {width,height,rows,stock,ready}=data||{};
    demand(valid(width,1000)&&valid(height,1000)&&width*height>0&&width*height<=200000&&
      Array.isArray(rows)&&valid(rows.length)&&stock&&typeof stock==='object'&&!Array.isArray(stock));
    const ids=new Set(),types=new Map();
    for(const r of rows){
      demand(r&&code(r.id)&&Object.hasOwn(stock,r.id)&&quantity(stock[r.id]?.before)&&text(stock[r.id].title)&&
        valid(r.serial,4294967294)&&r.serial>0&&!ids.has(r.serial)&&Number.isSafeInteger(r.col)&&Number.isSafeInteger(r.row)&&
        (r.reason===null?valid(r.col,width-1)&&valid(r.row,height-1)&&stock[r.id].before<2000000000:text(r.reason)));
      ids.add(r.serial);types.set(r.id,(types.get(r.id)||0)+1);
    }
    demand(types.size===Object.keys(stock).length&&types.size<=10000&&ready===rows.filter(r=>!r.reason).length);
    return types;
  }
  function select(data,scope){
    const {rows,width,height}=data;
    const validCircle=scope.kind==='circle'&&valid(scope.col,width-1)&&valid(scope.row,height-1)&&
      valid(scope.radius,512)&&scope.radius>0;
    const manual=scope.kind==='picked'&&Array.isArray(scope.serials)&&scope.serials.length<=rows.length&&
      scope.serials.every((s,i,a)=>valid(s,4294967294)&&s>0&&(!i||a[i-1]<s));
    demand(validCircle||manual||scope.kind==='world','中心需在地图内，半径限 1 至 512 格。');
    const wanted=new Set(manual?scope.serials:[]);
    const inside=manual?r=>wanted.has(r.serial):validCircle?
      r=>(r.col-scope.col)**2+(r.row-scope.row)**2<=scope.radius**2:()=>true;
    const picked=new Set(),cells=new Set(),added=new Map();
    let protectedCount=0;
    for(const r of rows){
      if(!inside(r))continue;
      if(r.reason){protectedCount++;continue;}
      picked.add(r.serial);cells.add(r.col+','+r.row);
      added.set(r.id,(added.get(r.id)||0)+1);
    }
    demand(!manual||wanted.size===picked.size,'有勾选项无法确认，请重新选择。');
    const overlap=rows.filter(r=>!picked.has(r.serial)&&cells.has(r.col+','+r.row)).length;
    const overflow=[...added].some(([id,n])=>!quantity(data.stock[id].before+n));
    return {picked,protectedCount,added,overlap,overflow};
  }
  function verify(result,data,name,sha,size,scope,prior=null){
    response(result);
    const p=result.project;
    demand(p&&hash(result.revision)&&result.verified_rollback===true&&p.format==='ctw-ground-collection/1'&&
      file(name)&&name===p.file&&hash(sha)&&sha===p.source_sha256&&hash(p.copy_sha256)&&p.copy_sha256!==sha&&
      valid(size,67108864)&&p.source_bytes===size&&p.copy_bytes>=8&&
      ['objects','residents','creatures','quests','moved_links'].every(k=>valid(p[k],size))&&
      scope?.kind&&p.scope?.kind===scope.kind&&(scope.kind==='world'||
        (scope.kind==='picked'?JSON.stringify(p.scope.serials)===JSON.stringify(scope.serials):
        ['col','row','radius'].every(k=>p.scope[k]===scope[k]))),'清单、来源或所选范围不一致。');
    const {picked,protectedCount,added,overlap,overflow}=select(data,scope);
    demand(!overflow&&picked.size>0&&p.kept+picked.size===data.rows.length&&p.same_cell_kept===overlap&&
      p.protected===protectedCount&&Array.isArray(p.serials)&&p.serials.length===picked.size&&
      p.serials.every((n,i,a)=>picked.has(n)&&(!i||a[i-1]<n))&&size-p.copy_bytes===picked.size*169&&
      Array.isArray(p.stock)&&p.stock.length===added.size,'地面减少数、同格保留数或文件长度不一致。');
    for(const row of p.stock){
      demand(row&&added.has(row.id)&&row.amount===added.get(row.id)&&row.before===data.stock[row.id].before&&
        row.after===row.before+row.amount&&quantity(row.after),'库存增量或物品类别与所选记录不符。');
      added.delete(row.id);
    }
    if(prior)demand(prior.revision===result.revision&&JSON.stringify(prior.project)===JSON.stringify(p),'导出结果与预览不一致。');
    if(prior||result.data)demand(['project_path','original_path','save_path'].every(k=>text(result[k])),'未返回保留目录。');
    return p;
  }
  function compare(r,source,data,types){
    response(r);
    demand(r.source_sha256===source.sha256&&r.same_world_confirmed===false&&hash(r.backup_sha256)&&
      r.width===data.width&&r.height===data.height&&r.current===data.rows.length&&valid(r.previous)&&Array.isArray(r.items));
    const names=new Set();
    let previous=0,current=0,conflicts=0;
    for(const i of r.items){
      demand(i&&code(i.id)&&!names.has(i.id)&&text(i.title)&&['previous','current','paired','moved','different'].every(k=>valid(i[k]))&&
        i.previous+i.current>0&&i.current===(types.get(i.id)||0)&&i.paired<=Math.min(i.previous,i.current)&&i.moved<=i.paired&&
        i.different<=i.current-i.paired&&(i.previous?quantity(i.before):i.before===null||quantity(i.before))&&
        (i.current?i.after===data.stock[i.id].before:i.after===null||quantity(i.after)));
      if(r.backup_sha256===source.sha256)demand(i.current===i.previous&&i.after===i.before&&!i.moved&&!i.different);
      names.add(i.id);previous+=i.previous;current+=i.current;conflicts+=i.different;
    }
    demand(previous===r.previous&&current===r.current&&conflicts===r.conflicts);
    return r;
  }
  const summary=s=>s.kind==='picked'?'手选':s.kind==='world'?'全图':'中心 '+s.col+', '+s.row+' · 半径 '+s.radius+' 格';
  const shown=n=>n===null?'—':String(n);
  const diff=(a,b)=>a===null||b===null?'—':(b>a?'+':'')+(b-a);
  const table=(head,body)=>'<table class="v2-table"><thead><tr>'+head.map(k=>'<th>'+k+'</th>').join('')+
    '</tr></thead><tbody>'+(body||'<tr><td class="empty-state" colspan="'+head.length+'">没有符合条件的记录</td></tr>')+'</tbody></table>';

  async function open(opts){
    const {slot,data:disk,invoke,escape:esc,dialog,isCurrent,slotLabel,retained}=opts;
    const source=retained?null:{profile:slot.profile,slot:slot.slot,file:disk.file,sha256:disk.sha256};
    dialog('地面物品收集 · 独立副本',`<section id="saved-drops">
      <div class="gd-row"><strong id="gd-world"></strong><span id="gd-count"></span>
        <button class="btn" id="gd-backup" hidden>对照备份</button>
        <button class="btn" id="gd-open">复核副本…</button>
        <button class="btn" id="gd-choose">换存档…</button></div>
      <div id="gd-panel" hidden>
        <div class="gd-row" id="gd-filter">
          <select id="gd-mode" aria-label="收集范围"><option value="picked">手选</option><option value="circle">按坐标</option><option value="world">全图</option></select>
          <div id="gd-coords" hidden>
            <label>X<input type="number" id="gd-x" min="0"></label><label>Y<input type="number" id="gd-y" min="0"></label>
            <label>半径<input type="number" id="gd-radius" min="1" max="512"></label>
          </div>
          <input type="search" id="gd-query" aria-label="搜索物品" placeholder="名称、ID、#序号或 x,y">
          <select id="gd-status" aria-label="筛选状态"><option value="all">全部记录</option><option value="ready">可选</option>
            <option value="picked">已选</option><option value="kept">保留</option></select>
        </div>
        <div id="gd-overview" hidden></div>
        <div id="gd-scroll"></div>
        <div class="gd-row" id="gd-nav"><button class="btn" id="gd-prev">上一页</button><span id="gd-page"></span>
          <button class="btn" id="gd-next">下一页</button><span id="gd-selected"></span>
          <button class="btn soft" id="gd-visible">勾选本页</button><button class="btn" id="gd-clear">清除选择</button></div>
        <div class="gd-row" id="gd-actions"><span id="gd-goal"></span>
          <button class="btn" id="gd-return" hidden>返回选择</button>
          <button class="btn soft" id="gd-check">核对差异</button>
          <button class="btn primary" id="gd-export" hidden>导出收集副本</button></div>
      </div>
      <div class="help" role="status" id="gd-note">正在核对库存和地面物品…</div>
    </section>`);
    const host=document.getElementById('saved-drops'),el=k=>host.querySelector('#gd-'+k);
    const alive=()=>host.isConnected&&isCurrent();
    const message=(s,warn=false)=>{el('note').textContent=s;el('note').classList.toggle('gold',warn);};
    const view=k=>{el('scroll').dataset.view=k;el('scroll').scrollTop=0;};
    const picked=new Set();
    let data,types,size,radius,mode='list',page=0,listPage=0,visible=[],slice=[],candidate=null,preview=null,baseline=null;
    let busy=false;
    const batch=48;
    const issue=e=>message(String(e?.message||e),true);
    const backToWorlds=()=>{if(alive()&&!busy)choose(opts);};
    el('choose').onclick=backToWorlds;
    el('world').textContent=retained?'留存副本':slotLabel(slot)+' · '+source.file;
    el('world').title=source?.sha256||'';
    function lock(on){
      busy=on;
      host.inert=on;
      host.setAttribute('aria-busy',String(on));
    }
    async function call(label,fn,show){
      if(busy||!alive())return;
      lock(true);message(label);
      try{
        const r=await fn();
        if(alive())show(r);
      }catch(e){if(alive())issue(e);}
      finally{
        if(host.isConnected){
          lock(false);
          if(!isCurrent()){el('panel').hidden=true;message('世界已经切换，请重新打开。',true);}
        }
      }
    }
    function scope(){
      if(el('mode').value==='picked')return {kind:'picked',serials:[...picked].sort((a,b)=>a-b)};
      if(el('mode').value==='world')return {kind:'world'};
      return {kind:'circle',col:el('x').valueAsNumber,row:el('y').valueAsNumber,radius:el('radius').valueAsNumber};
    }
    function list(){
      const area=scope(),manual=area.kind==='picked',circle=area.kind==='circle';
      el('coords').hidden=!circle;
      el('visible').hidden=el('clear').hidden=!manual;
      candidate=null;
      try{candidate=select(data,area);}catch(e){issue(e);}
      const selected=candidate?.picked||new Set();
      const q=el('query').value.trim().toLowerCase().replaceAll('，',',').replace(/\s/g,'');
      const filter=el('status').value;
      visible=data.rows.filter(r=>{
        if(filter==='ready'&&r.reason||filter==='picked'&&!selected.has(r.serial)||filter==='kept'&&!r.reason)return false;
        if(q.startsWith('#'))return q==='#'+r.serial;
        if(q.includes(','))return q===r.col+','+r.row;
        return [r.id,data.stock[r.id].title,String(r.serial)].some(s=>s.toLowerCase().replace(/\s/g,'').includes(q));
      });
      const off=selected.size-visible.filter(r=>selected.has(r.serial)).length;
      el('selected').textContent='已选 '+selected.size+' 条'+(off?'（筛选外 '+off+'）':'');
      el('clear').disabled=!picked.size;
      el('check').disabled=!selected.size||!!candidate?.overflow;
      el('goal').textContent=selected.size?'预计入库 '+selected.size+' 件 · '+candidate.added.size+' 种 · 同格保留 '+candidate.overlap+' 条':
        data.rows.length?'请先选择物品或范围':'此世界没有地面物品';
      if(candidate?.overflow)message('有物品入库后超过 20 亿，请缩小范围。',true);
      else if(candidate)message((manual?'点击格坐标可切换为圆形范围。':(circle?
        (radius?'本机法术半径 '+radius+' 格。':'未确认法术半径，请自行填写。')+'按格心计算，包含边界。':'全图包含筛选外记录。')+
        '范围内另保留 '+candidate.protectedCount+' 条。')+'仅转移副本中的记录，不施法、不扣法力。');
    }

    function render(reset=false){
      const pane=mode==='list',review=mode==='review',compareMode=mode==='compare';
      if(reset)page=0;
      el('filter').hidden=!pane;
      el('overview').hidden=pane;
      el('return').hidden=pane||!!retained;
      el('check').hidden=!pane;
      el('export').hidden=!review||!!retained||!!preview?.save_path;
      el('backup').hidden=!pane||!!retained;
      el('nav').hidden=false;
      view(mode);
      if(pane){list();listPage=page;}
      else {
        el('clear').hidden=el('visible').hidden=true;
        el('selected').textContent='';
        if(review){
          const p=preview.project;
          visible=p.stock;
          el('overview').textContent=summary(p.scope)+' · 移入 '+p.serials.length+' 件 · 保留 '+p.kept+' 条（同格 '+p.same_cell_kept+' 条） · '+p.residents+' 名居民和 '+p.quests+' 条任务不变';
          el('goal').textContent=(preview.save_path?'已复核':'原样回退通过')+' · '+p.stock.length+' 种库存 · 副本减少 '+(p.source_bytes-p.copy_bytes)+' 字节';
          message(preview.save_path?'副本位置 '+preview.save_path:'已核对地面记录、完整库存、地图、对象、居民、科技和任务。原件与结果会分别保存，游戏加载待验。');
          el('note').title=preview.save_path||'';
        }else{
          visible=baseline.items;
          el('overview').textContent='同名备份 '+baseline.previous+' 条 → 当前 '+baseline.current+' 条 · 同号冲突 '+baseline.conflicts+' 条';
          el('goal').textContent='地面数量和库存各自对照';
          message('同号、同标记、同资源才配对。备份先后、世界身份和库存增减原因都未确认。');
        }
      }
      const pages=Math.max(1,Math.ceil(visible.length/batch));
      page=Math.min(page,pages-1);
      slice=visible.slice(page*batch,(page+1)*batch);
      el('prev').disabled=!page;el('next').disabled=page+1===pages;
      el('page').textContent=(page+1)+' / '+pages+' · '+visible.length+' 条';
      if(pane)el('visible').disabled=!slice.some(r=>!r.reason&&!picked.has(r.serial));
      const draw=(head,body)=>{el('scroll').innerHTML=table(head,body);};
      if(pane){
        draw(['选择','物品和序号','格坐标','库存','状态'],slice.map(r=>{
          const selected=candidate?.picked.has(r.serial);
          const inside=valid(r.col,data.width-1)&&valid(r.row,data.height-1);
          return `<tr><td><input type="checkbox" data-gd-id="${r.serial}" aria-label="选择 #${r.serial}" ${selected?'checked':''} ${!r.reason&&el('mode').value==='picked'?'':'disabled'}></td>
            <td title="${esc(r.id)}">${esc(data.stock[r.id].title)} · #${r.serial}</td>
            <td><button class="gd-location" data-gd-pos="${r.serial}" title="以此格为中心" ${inside?'':'disabled'}>${r.col}, ${r.row}</button></td>
            <td>${data.stock[r.id].before}</td><td class="${selected?'green':''}">${r.reason?esc(r.reason):selected?'已选':candidate&&el('mode').value==='circle'?'范围外':'可选'}</td></tr>`;
        }).join(''));
      }else if(compareMode){
        draw(['物品','地面 · 备份 → 当前','同标记','换格','库存 · 备份 → 当前','库存变化'],slice.map(i=>
          `<tr><td title="${esc(i.id)}">${esc(i.title)}</td><td>${i.previous} → ${i.current}</td><td>${i.paired}</td><td>${i.moved}</td>
            <td>${shown(i.before)} → ${shown(i.after)}</td><td>${diff(i.before,i.after)}</td></tr>`).join(''));
      }else{
        draw(['物品','原库存','移入数量','副本库存'],slice.map(r=>
          `<tr><td title="${esc(r.id)}">${esc(data.stock[r.id].title)}</td><td>${r.before}</td><td class="green">+${r.amount}</td><td>${r.after}</td></tr>`).join(''));
      }
    }

    const redraw=()=>{if(!busy&&alive()&&mode==='list')render(true);};
    el('mode').onchange=el('status').onchange=redraw;
    for(const k of ['query','x','y','radius'])el(k).oninput=redraw;
    el('prev').onclick=()=>{if(!busy&&page>0){page--;render();}};
    el('next').onclick=()=>{if(!busy&&!el('next').disabled){page++;render();}};
    el('scroll').onchange=e=>{
      if(busy||!alive()||mode!=='list'||el('mode').value!=='picked')return;
      const id=Number(e.target.dataset.gdId);
      if(!slice.some(r=>!r.reason&&r.serial===id))return;
      if(e.target.checked)picked.add(id);else picked.delete(id);
      const top=el('scroll').scrollTop;render();el('scroll').scrollTop=top;
      el('scroll').querySelector('[data-gd-id="'+id+'"]')?.focus({preventScroll:true});
    };
    el('scroll').onclick=e=>{
      const b=e.target.closest('[data-gd-pos]');
      if(!b||b.disabled||busy||!alive())return;
      const r=slice.find(i=>i.serial===Number(b.dataset.gdPos));
      if(!r)return;
      el('mode').value='circle';el('x').value=r.col;el('y').value=r.row;redraw();
      if(!el('radius').value)el('radius').focus();
    };
    el('visible').onclick=()=>{if(!busy){for(const r of slice)if(!r.reason)picked.add(r.serial);render();}};
    el('clear').onclick=()=>{if(!busy){picked.clear();render(true);}};
    el('return').onclick=()=>{
      if(busy||retained)return;
      mode='list';page=listPage;preview=null;el('note').title='';render();
    };
    el('backup').onclick=()=>call('正在对照同名备份…',()=>invoke('compare_saved_drops',{source}),r=>{
      baseline=compare(r,source,data,types);mode='compare';render(true);
    });
    el('check').onclick=()=>{
      if(mode!=='list'||el('check').disabled||retained)return;
      const area=scope();
      call('正在复算入库数量、记录边界和逆向还原…',()=>invoke('preview_saved_collection',{source,scope:area}),r=>{
        verify(r,data,source.file,source.sha256,size,area);
        preview=r;mode='review';render(true);
      });
    };
    el('export').onclick=()=>{
      if(mode!=='review'||!preview||preview.save_path||retained)return;
      const area=preview.project.scope;
      call('正在重新读取原件并保存独立副本…',()=>invoke('export_saved_collection',{source,scope:area,revision:preview.revision}),r=>{
        verify(r,data,source.file,source.sha256,size,area,preview);
        preview=r;render();
      });
    };
    el('open').onclick=()=>call('请选择含 collection.json 的目录…',()=>invoke('open_saved_collection'),r=>{
      if(r?.cancelled){message('已取消，当前选择未变。');return;}
      validateArchive(r);
      open({...opts,retained:r});
    });
    function prepare(r){
      response(r);
      if(retained){
        validateArchive(r);
        preview=r;mode='review';
        el('world').textContent='已留存 · '+r.project.file;
        el('world').title=r.project.source_sha256;
      }else{
        demand(identity(r.source,source)&&hash(source.sha256)&&file(source.file)&&valid(r.size,67108864)&&r.size>=8&&
          (!disk.size||r.size===disk.size)&&(r.radius===null||valid(r.radius,512)&&r.radius>0));
        types=inspect(r.data);size=r.size;radius=r.radius;
        const available=new Map(disk.entries.map(i=>[i.id,i.quantity]));
        demand([...types.keys()].every(k=>available.get(k)===r.data.stock[k].before),'地面物品与刚才读取的库存数量不符，请重选世界。');
        el('radius').value=radius??'';
        el('x').max=r.data.width-1;el('y').max=r.data.height-1;
      }
      data=r.data;
      el('count').textContent=data.width+' × '+data.height+' · '+data.rows.length+' 条 · 可选 '+data.ready+' 条';
      el('panel').hidden=false;render(true);
    }
    if(retained)prepare(retained);
    else await call('正在核对库存和地面物品…',()=>invoke('read_saved_drops',{source}),prepare);
  }

  function validateArchive(r){
    response(r);inspect(r.data);
    const p=r.project;
    verify(r,r.data,p?.file,p?.source_sha256,p?.source_bytes,p?.scope);
  }
  function choose({invoke,dialog,escape,isCurrent,slotLabel}){
    const common={invoke,dialog,escape,isCurrent,slotLabel};
    let busy=false;
    window.CTWSaveBasics.chooseWorld({...common,title:'收集副本 · 选择存档',button:'查看地面物品',
      hint:'仅查看磁盘记录。手选、按坐标或全图收集，原存档保持不变。',
      submit:(slot,data)=>open({...common,slot,data}),
      backLabel:'复核收集副本…',back:async()=>{
        const host=document.getElementById('sb-choose');
        if(busy||!host)return;
        const note=host.querySelector('[role=status]');
        busy=true;host.inert=true;
        try{
          const r=await invoke('open_saved_collection');
          if(!host.isConnected||!isCurrent()||r?.cancelled)return;
          validateArchive(r);open({...common,retained:r});
        }catch(e){if(host.isConnected)note.textContent=String(e?.message||e);}
        finally{host.inert=false;busy=false;}
      }
    });
  }
  window.CTWSavedDrops={choose,open};
})();
