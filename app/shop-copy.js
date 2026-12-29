// Session drafts are independent of the shop in the loaded world.
(() => {
  'use strict';
  const limits={price:100000000,pack:1000000};
  const fields=Object.keys(limits);
  const number=(n,max=Number.MAX_SAFE_INTEGER)=>Number.isSafeInteger(n)&&n>=0&&n<=max;
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const key=r=>JSON.stringify([r.file,r.index]);
  const id=r=>r.id.toLowerCase();
  const same=(a,b)=>fields.every(k=>a[k]===b[k]);
  const count=r=>fields.filter(k=>r.before[k]!==r.after[k]).length;
  const quote=q=>q&&fields.every(k=>q[k]===null||number(q[k],limits[k]));
  const valid=(row,catalog)=>{
    const src=row&&catalog.byKey.get(key(row));
    return src&&src.id===row.id&&src.file_revision===row.file_revision&&
      quote(row.before)&&same(src.before,row.before)&&quote(row.after)&&count(row)>0&&
      fields.every(k=>row.before[k]===null||row.after[k]!==null);
  };
  function catalogFrom(data){
    const fail=()=>{throw Error('商店资源目录不完整，请重新打开。');};
    if(!data?.ok||data.read_only!==true||!Array.isArray(data.rows)||!data.rows.length||
       data.rows.length!==data.total||!number(data.files))fail();
    const byKey=new Map(),files=new Map(),ids=new Map();
    for(const r of data.rows){
      if(!r||typeof r.file!=='string'||!r.file||typeof r.name!=='string'||typeof r.id!=='string'||
        !/^[\p{L}\p{N}_.:-]+$/u.test(r.id)||typeof r.no_shop!=='boolean'||!hash(r.file_revision)||
        !number(r.index)||byKey.has(key(r))||!quote(r.before))fail();
      const f=files.get(r.file)||{hash:r.file_revision,total:0};
      if(f.hash!==r.file_revision||f.total!==r.index)fail();
      f.total++;
      files.set(r.file,f);
      ids.set(id(r),(ids.get(id(r))||0)+1);
      byKey.set(key(r),r);
    }
    // An XML may be empty and contribute no entries.
    if(files.size>data.files||ids.size!==data.unique||Array.from(ids.values()).filter(n=>n>1).length!==data.duplicates)fail();
    return {rows:data.rows,byKey,files,ids};
  }
  const summaryMatches=(r,p)=>r?.ok===true&&r.read_only===true&&r.verified_rollback===true&&
    hash(r.revision)&&r.revision===p.revision&&['entries','fields','files','bytes','unchanged'].every(k=>r[k]===p[k]);
  function checkPreview(r,catalog,wanted){
    const p=r?.document?.project;
    if(!p||p.format!=='ctw-shop-copy/1'||!Array.isArray(p.changes)||!p.changes.length||p.changes.length>4096||
      !Array.isArray(p.files)||!number(r.bytes)||!r.bytes||wanted&&wanted.size!==p.changes.length)return false;
    const seen=new Set(),files=new Map();
    let fields=0,unchanged=0;
    for(const row of p.changes){
      if(!valid(row,catalog)||seen.has(key(row)))return false;
      const original=wanted?.get(key(row));
      if(wanted&&(!original||!same(original.after,row.after)))return false;
      fields+=count(row);
      files.set(row.file,(files.get(row.file)||0)+1);
      seen.add(key(row));
    }
    for(const f of p.files){
      const source=catalog.files.get(f?.file);
      if(!source||!files.has(f.file)||source.hash!==f.original||f.edited!==files.get(f.file)||
         f.total!==source.total||!hash(f.copy)||f.original===f.copy)return false;
      files.delete(f.file);
      unchanged+=f.total-f.edited;
    }
    return !files.size&&p.fields===fields&&summaryMatches(r,{entries:seen.size,fields,
      files:p.files.length,unchanged,bytes:r.bytes,revision:r.document.revision});
  }
  const panel=[
    '<section id="shop-copy">',
    '<div class="sx-bar"><input id="sx-search" type="search" placeholder="搜索中文名或 ID" aria-label="搜索商店资源">',
    '<select id="sx-file" aria-label="资源来源"><option value="">全部来源</option></select>',
    '<select id="sx-filter" aria-label="资源状态"><option value="">全部条目</option><option value="draft">已暂存</option>',
    '<option value="duplicate">重名资源</option><option value="missing">未填写字段</option>',
    '<option value="zero">含零值</option><option value="flag">含 no_shop 标记</option></select>',
    '<button class="btn" id="sx-import">导入草稿…</button><input type="file" id="sx-upload" accept=".json,application/json" hidden></div>',
    '<div class="sx-main"><section class="sx-left"><div class="sx-columns"><span>资源与来源</span><span>售价 / G</span><span>每包数量</span></div>',
    '<div id="sx-list"></div><div class="sx-bar sx-pager"><span id="sx-results"></span>',
    '<button class="textbtn" id="sx-prev">上一页</button><span id="sx-page"></span><button class="textbtn" id="sx-next">下一页</button></div></section>',
    '<section class="sx-side"><div id="sx-empty"><b>选择一条资源</b><p>在左侧选择要编辑的商品。同名条目按文件和序号分别处理。</p>',
    '<p>价格和数量取自本地 XML，可能与本局不同。导出不会更改本局商品。</p></div>',
    '<div id="sx-report" hidden></div>',
    '<div id="sx-edit" hidden><h3 id="sx-title"></h3><div id="sx-origin"></div><div id="sx-note"></div>',
    '<div class="sx-values"><span>字段</span><span>原文件</span><span>副本</span>',
    '<label for="sx-price">每包售价 / G</label><b id="sx-was-price"></b><input id="sx-price" inputmode="numeric" autocomplete="off">',
    '<label for="sx-pack">每包数量</label><b id="sx-was-pack"></b><input id="sx-pack" inputmode="numeric" autocomplete="off"></div>',
    '<div id="sx-unit"></div><div id="sx-tip"></div><div class="sx-bar"><button class="btn" id="sx-remove">移除</button>',
    '<button class="btn" id="sx-reset">重置输入</button><button class="btn soft" id="sx-add">暂存修改</button></div></div></section></div>',
    '<div id="sx-status" role="status"></div><div class="sx-bar sx-actions"><strong id="sx-total"></strong>',
    '<button class="btn" id="sx-undo">撤销</button><button class="btn" id="sx-redo">重做</button><button class="btn" id="sx-clear">清空</button>',
    '<button class="btn soft" id="sx-review">核对差异</button><button class="btn" id="sx-verify" title="选择含 shop-project.json 的目录">核对副本…</button>',
    '<button class="btn" id="sx-bundle">暂存到整合</button><button class="btn primary" id="sx-export">导出副本</button></div></section>'
  ].join('');
  window.CTWShopCopies=({dialog,escape,invoke,xmlBundle,active,query})=>{
    let draft=new Map(),undo=[],redo=[];
    function refresh(){
      const button=document.querySelector('[data-shop-copy]');
      const label=draft.size?'商店副本 · '+draft.size:'商店副本…';
      if(button&&button.textContent!==label)button.textContent=label;
    }
    async function open(){
      dialog('商店副本',panel);
      const host=document.getElementById('shop-copy'),el=k=>host.querySelector('#sx-'+k);
      const current=()=>host.isConnected&&active();
      let catalog,filtered=[],page=0,selected=null,checked=null,exportable=false,busy=true,dirty=false,stale=false;
      const size=40;
      const mark=(msg,warn=false)=>{el('status').textContent=msg;el('status').classList.toggle('gold',warn);};
      const display=n=>n===null?'未填写':n.toLocaleString('zh-CN');
      const entered=()=>{
        const value={};
        for(const k of fields){
          const raw=el(k).value.trim();
          if(raw==='')value[k]=selected.before[k];
          else if(/^\d+$/.test(raw)&&number(Number(raw),limits[k]))value[k]=Number(raw);
          else return null;
        }
        return value;
      };
      const bundleAction=xmlBundle.link(el('bundle'),()=>checked?.document,mark);
      function controls(){
        const frozen=busy||!catalog;
        for(const k of ['search','file','filter','import','undo','redo','clear','review','verify','export'])el(k).disabled=frozen||dirty;
        el('undo').disabled||=!undo.length;
        el('redo').disabled||=!redo.length;
        el('review').disabled||=!draft.size||stale;
        el('clear').disabled||=!draft.size;
        el('verify').disabled||=!checked;
        bundleAction(frozen||dirty||stale||!current());
        el('export').disabled||=!exportable;
        el('prev').disabled=frozen||dirty||!page;
        el('next').disabled=frozen||dirty||(page+1)*size>=filtered.length;
        el('list').inert=el('edit').inert=frozen||stale;
      }
      function syncInput(){
        if(!selected){dirty=false;controls();return;}
        const prior=draft.get(key(selected)),after=entered(),before=selected.before;
        dirty=!after||!same(after,prior?.after||before);
        el('remove').disabled=!prior||dirty;
        el('reset').disabled=!dirty;
        el('add').disabled=!after||!dirty||same(after,before)||(!prior&&draft.size>=4096);
        el('add').textContent=prior?'更新草稿':'暂存修改';
        const unit=q=>q?.price&&q.pack?(q.price/q.pack).toLocaleString('zh-CN',{maximumFractionDigits:8})+' G':'—';
        const original=unit(before),updated=unit(after);
        el('unit').textContent=original==='—'&&updated==='—'?'折合单价暂不可算':
          '折合单价　'+original+(original===updated?'':' → '+updated);
        el('tip').textContent=!after?'请输入非负整数。售价至多 1 亿，数量至多 100 万。':
          dirty&&prior&&same(after,before)?'恢复原值请重置输入，再从草稿移除。':
          dirty?'先暂存修改或重置输入，再选择其他条目。':
          '留空保留原值。零值不参与估价。';
        controls();
      }
      function report(){
        const visible=!selected&&!!checked;
        el('report').hidden=!visible;el('empty').hidden=!!selected||visible;
        if(!visible)return;
        const files=checked.document.project.files;
        const flagged=Array.from(draft.keys()).filter(k=>catalog.byKey.get(k).no_shop).length;
        el('report').innerHTML='<header class="sx-bar"><h3>已核对 '+files.length+' 份 XML</h3></header>'+
          '<p>变更 '+checked.entries+' 条，另 '+checked.unchanged+' 条保持原样。可点击左侧条目继续编辑。</p>'+
          (flagged?'<p class="gold">'+flagged+' 条保留 no_shop 标记。</p>':'')+
          files.map(f=>'<div><b>'+escape(f.file)+'</b><small>变更 '+f.edited+' / '+f.total+' 条</small></div>').join('');
      }
      function edit(row){
        selected=row;
        report();el('edit').hidden=!row;
        if(row){
          const prior=draft.get(key(row));
          el('title').textContent=row.name||row.id;
          el('origin').textContent=row.id+' · '+row.file+' · 第 '+(row.index+1)+' 条';
          el('note').textContent=[catalog.ids.get(id(row))>1?'同名资源，修改只影响所选记录':'',
            row.no_shop?'保留 no_shop 标记，修改价格不会取消限制':''].filter(Boolean).join('。');
          for(const k of fields){
            el('was-'+k).textContent=display(row.before[k]);
            el(k).value=(prior?.after||row.before)[k]??'';
            el(k).placeholder='保留原值';
          }
        }
        syncInput();
      }
      function render(reset=true){
        const changes=Array.from(draft.values());
        stale=changes.some(r=>!valid(r,catalog));
        if(stale)selected=null;
        const needle=el('search').value.trim().toLowerCase(),file=el('file').value;
        const mode=el('filter').value;
        const matches=r=>{
          switch(mode){
            case 'draft':return !stale&&draft.has(key(r));
            case 'duplicate':return catalog.ids.get(id(r))>1;
            case 'missing':return fields.some(k=>r.before[k]===null);
            case 'zero':return fields.some(k=>r.before[k]===0);
            case 'flag':return r.no_shop;
            default:return true;
          }
        };
        filtered=catalog.rows.filter(r=>(!file||r.file===file)&&matches(r)&&
          (!needle||r.name.toLowerCase().includes(needle)||id(r).includes(needle)));
        const pages=Math.max(1,Math.ceil(filtered.length/size));
        page=Math.max(0,Math.min(page,pages-1));
        const list=el('list'),scroll=reset?0:list.scrollTop;
        const visible=filtered.slice(page*size,(page+1)*size);
        if(!visible.includes(selected))selected=null;
        list.innerHTML=visible.map((r,i)=>{
          const change=!stale&&draft.get(key(r));
          const numberCell=k=>change&&change.before[k]!==change.after[k]?
            '<span><s>'+display(change.before[k])+'</s><b>'+display(change.after[k])+'</b></span>':'<span>'+display(r.before[k])+'</span>';
          const line=r.file+' · 第 '+(r.index+1)+' 条';
          return '<button class="sx-row" data-sx-row="'+i+'" aria-pressed="'+(r===selected)+'" title="'+escape(line)+'">'+
            '<span><b>'+escape(r.name||r.id)+'</b> '+(r.name!==r.id?escape(r.id):'')+
            (catalog.ids.get(id(r))>1?' <em>重名</em>':'')+
            '<small>'+escape(line)+'</small></span>'+fields.map(numberCell).join('')+'</button>';
        }).join('')||'<div class="empty-state">没有匹配的资源</div>';
        list.scrollTop=scroll;
        el('results').textContent=filtered.length.toLocaleString('zh-CN')+' / '+catalog.rows.length.toLocaleString('zh-CN')+' 项';
        el('page').textContent=(page+1)+' / '+pages;
        el('total').textContent='草稿 '+draft.size+' 条 · '+changes.reduce((n,r)=>n+count(r),0)+' 个字段 · '+new Set(changes.map(r=>r.file)).size+' 个文件';
        el('filter').options[1].textContent='已暂存 ('+draft.size+')';
        if(stale)mark('来源已变化。清空旧草稿或导入与当前资源相符的草稿。',true);
        edit(selected);refresh();
      }
      function replace(next,remember=true){
        if(remember){undo.push(draft);undo=undo.slice(-32);redo=[];}
        checked=null;exportable=false;draft=next;mark('');render(false);
      }
      function showDraft(){
        el('search').value='';el('file').value='';el('filter').value='draft';page=0;selected=null;
      }
      el('list').onclick=e=>{
        const b=e.target.closest('[data-sx-row]');
        if(!b||busy||stale||!current())return;
        if(dirty){el('tip').textContent='本条尚未暂存，请先暂存或重置输入。';return;}
        for(const n of el('list').querySelectorAll('[data-sx-row]'))n.setAttribute('aria-pressed',String(n===b));
        edit(filtered[page*size+Number(b.dataset.sxRow)]);
      };
      for(const k of fields)el(k).oninput=syncInput;
      el('reset').onclick=()=>edit(selected);
      el('add').onclick=()=>{
        if(!selected||busy||stale||el('add').disabled)return;
        const {file,index,id,file_revision,before}=selected;
        const row={file,index,id,file_revision,before,after:entered()};
        if(valid(row,catalog))replace(new Map(draft).set(key(row),row));
      };
      el('remove').onclick=()=>{const next=new Map(draft);next.delete(key(selected));replace(next);};
      el('undo').onclick=()=>{redo.push(draft);replace(undo.pop(),false);};
      el('redo').onclick=()=>{undo.push(draft);replace(redo.pop(),false);};
      el('clear').onclick=()=>replace(new Map());
      el('prev').onclick=()=>{page--;render();};
      el('next').onclick=()=>{page++;render();};
      el('search').oninput=el('file').onchange=el('filter').onchange=()=>{page=0;render();};
      async function run(action,file){
        if(busy||dirty||!current()||!catalog||el(action).disabled)return;
        const prior=checked,changes=Array.from(draft.values());
        busy=true;
        if(action==='review'||action==='import'){checked=null;exportable=false;report();}
        if(action==='export')exportable=false;
        controls();mark(action==='verify'?'请选择含 shop-project.json 的目录…':action==='export'?'正在生成并回读副本…':'正在核对资源原值和差异…');
        try{
          if(file&&file.size>2097152)throw Error('商店草稿超过 2 MiB');
          const document=file?await file.text():null;
          if(!current())return;
          const r=action==='verify'?await invoke('verify_shop_copy',{revision:prior.revision}):
            action==='export'?await invoke('export_shop_copy',{changes,revision:prior.revision}):
            await invoke('preview_shop_copy',{changes:file?null:changes,document});
          if(!current())return;
          if(action==='verify'&&r?.cancelled===true&&r.ok===false){mark('已取消核对，草稿保持不变。');return;}
          if(!r?.ok)throw Error(r?.error||'无法核对商店副本');
          if(action==='verify'||action==='export'){
            if(!summaryMatches(r,prior))throw Error('副本结果与当前预览不一致。');
            if(action==='export'){
              if(typeof r.folder!=='string'||!r.folder||typeof r.project_path!=='string'||
                r.project_path.replaceAll('\\','/')!==r.folder.replaceAll('\\','/')+'/shop-project.json')
                throw Error('导出目录和草稿不一致。');
              checked=prior;mark('已导出并核对 '+r.files+' 份 XML · '+r.project_path);
            }else mark('副本一致 · '+r.files+' 份 XML · '+r.fields+' 个字段变更 · 另 '+r.unchanged+' 条未改');
            return;
          }
          if(!checkPreview(r,catalog,file?null:draft))throw Error('草稿、来源或变更与目录不一致，请重新打开。');
          showDraft();
          if(file)replace(new Map(r.document.project.changes.map(v=>[key(v),v])));
          else render();
          checked=r;exportable=true;report();
          mark((file?'已导入并核对':'已核对')+' '+r.entries+' 条 · 另 '+r.unchanged+' 条未改 · 逐字节回退通过');
        }catch(e){if(current()){
          exportable=false;
          if(action==='export'){checked=null;report();}
          mark(String(e?.message||e),true);
        }}
        finally{busy=false;if(current())controls();}
      }
      el('import').onclick=()=>el('upload').click();
      el('upload').onchange=()=>{
        const f=el('upload').files?.[0];el('upload').value='';
        if(f)run('import',f);
      };
      for(const k of ['review','verify','export'])el(k).onclick=()=>run(k);
      controls();mark('正在读取本地资源文件…');
      try{
        const data=await invoke('get_shop_copy_catalog');
        if(!current())return;
        if(!data?.ok)throw Error(data?.error||'未能读取本地资源');
        catalog=catalogFrom(data);
        for(const file of catalog.files.keys())el('file').add(new Option(file,file));
        el('search').value=query();
        const skipped = Array.isArray(data.skipped_files) ? data.skipped_files : [];
        mark(skipped.length ? '已跳过 '+skipped.length+' 份无法核对的文件 · '+skipped.slice(0,3).join('、') :
          '独立 XML 副本 · 保留原文件及本局价格', !!skipped.length);
        render();
      }catch(e){if(current())mark(String(e?.message||e),true);}
      finally{busy=false;if(current())controls();}
    }
    window.addEventListener('click',e=>{
      const button=e.target.closest('[data-shop-copy]');
      if(!button||button.disabled||!active())return;
      e.preventDefault();e.stopImmediatePropagation();open();
    },true);
    return {refresh};
  };
})();
