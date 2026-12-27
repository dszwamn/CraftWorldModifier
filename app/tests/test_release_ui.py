"""Offline release acceptance tests. All write calls use isolated test doubles."""
import json
import unittest
from playwright.sync_api import expect, sync_playwright
from test_inventory_dismantle import HANDLER
from test_live_data import APP, CHROME, INIT, fixtures, stock_source

TEST_BRIDGE = """
const prior = window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke = (cmd,args) => {
 if(cmd === 'get_tech_node_detail'){
   const n=__F.get_tech_tree.nodes.find(n=>n.id===args.node_key);
   return Promise.resolve({ok:true,node:{...n,runtime_state:n.state,recipes:[]},scope:'本局记录'});
 }
 if(cmd !== 'save_item_categories')return prior(cmd,args);
 __callArgs.push({name:cmd,args:structuredClone(args)});
 if(window.rejectCategory)return Promise.resolve({ok:false,error:'本地配置只读'});
 const meta=__F.get_category_catalog;
 for(const id of args.item_ids) {
   const row=__F.read_items.items.find(r=>r.name_en===id);
   row.category=args.category||'工具';
   if(args.category)meta.overrides[id]=args.category;else delete meta.overrides[id];
 }
 if(args.category&&!meta.custom.includes(args.category))meta.custom.push(args.category);
 return Promise.resolve({ok:true,category:args.category,count:args.item_ids.length});
};
"""
LIVE = dict(connected=True,pid=123,writable=True,build=27594712,world_session='b'*64)
PREVIEW = 'preview_inventory_dismantle'
APPLY = 'dismantle_inventory_chunk'


class PlayerInterface(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.errors=[]
        self.data=fixtures()
        f=self.data
        f['connection_status']=LIVE.copy()
        f['read_basics'].update(ok=True,errors=[],timer_seconds=24)
        f['map_scan'].update(pid=123,world_session=f['read_basics']['world_session'])
        f['get_category_catalog']=dict(ok=True,custom=['常用材料'],automatic=[dict(name='工具')],overrides={})
        f['get_locked_items'].update(stock_source(123),ok=True,locked=[dict(name='locked',qty=4)])
        names=[('ladder','梯子',5),('boot','旧靴子',8),('locked','锁定数量',4),
               ('wood','木头',1),('money','金币',5),('dust','煤炭',10),('empty','空库存',0)]
        names += [('extra_'+str(i),'备用物品 '+str(i), 3) for i in range(93)]
        items=[dict(slot=hex(0x11000+i*0x298),name_en=name,name_cn=title,qty=qty,category='工具')
               for i,(name,title,qty) in enumerate(names)]
        f['read_items'].update(stock_source(123),ok=True,items=items,slots=len(items),stocked=len(items)-1)
        self.p=self.browser.new_page(viewport={'width':1280,'height':760},offline=True)
        self.p.set_default_timeout(6000)
        self.addCleanup(self.p.close)
        self.p.on("pageerror",lambda e:self.errors.append(str(e)))
        self.q=self.p.locator
        self.js=self.p.evaluate

    def open(self,page='items',view=''):
        self.p.add_init_script(INIT.replace('FIXTURE',json.dumps(self.data,ensure_ascii=False))+HANDLER+TEST_BRIDGE)
        self.p.goto((APP/'dist/index.html').as_uri()+'?page='+page+'&view='+view)
        self.js("()=>CTWLive.refresh()")

    def go(self, page, view=''):
        self.js("([p,v])=>{navigate(p,v);return CTWLive.refresh()}",[page,view])

    def calls(self,cmd):
        return self.js("name=>__callArgs.filter(x=>x.name===name).map(x=>x.args)",cmd)

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.js('window.__CTW_ERRORS||[]'),[])

    def add(self,indices):
        for i in indices:
            self.q(f'[data-item="{i}"] input[data-check]').check()
        self.q('[data-ds-save=checked]').click()
        self.go('items','dismantle')

    def test_persist_ids_without_selection_or_quantity(self):
        self.open()
        self.add([0,1,2])
        expect(self.q('[data-tray-check]')).to_have_count(3)
        expect(self.q('[data-tray-preview]')).to_be_disabled()
        expect(self.q('[data-tray-check=locked]')).to_be_disabled()
        self.q('[data-tray-check=ladder]').check()
        self.go('items')
        self.go('items','dismantle')
        expect(self.q('[data-tray-check]:checked')).to_have_count(0)
        self.q('[data-tray-check=boot]').check()
        self.p.reload()
        expect(self.q('[data-tray-check]')).to_have_count(3)
        expect(self.q('[data-tray-check]:checked')).to_have_count(0)
        self.assertEqual(self.js("JSON.parse(localStorage.getItem('ctw.inventory.disassembly.v1'))"),['ladder','boot','locked'])
        self.q('[data-tray-remove=locked]').click()
        expect(self.q('[data-tray-check]')).to_have_count(2)
        self.assertEqual(self.calls(PREVIEW)+self.calls(APPLY),[])

    def test_only_explicit_selection_reaches_preview_and_confirmation(self):
        self.open()
        self.add([0,1])
        self.q('[data-tray-check=ladder]').check()
        self.q('[data-tray-preview]').click()
        expect(self.q('[data-ds-qty]')).to_have_count(1)
        self.assertEqual([r['name_en'] for r in self.calls(PREVIEW)[-1]['rows']],['ladder'])
        self.assertFalse(self.calls(APPLY))
        self.q('[data-ds-qty]').fill('2')
        self.q('[data-ds-confirm]').click()
        self.p.wait_for_function("()=>__callArgs.some(x=>x.name==='dismantle_inventory_chunk')")
        self.assertEqual([(r['selection']['name_en'],r['count']) for r in self.calls(APPLY)],[('ladder',2)])
        expect(self.q('#ds-selection')).to_have_text('已选 0 项')
        self.assertEqual(self.js("__F.read_items.items.slice(0,2).map(r=>r.qty)"),[3,8])
        expect(self.q('[data-tray-check]')).to_have_count(2)

    def test_different_world_reused_slot_and_filter_clear_the_selection(self):
        self.open()
        self.add([0,1])
        box=self.q('[data-tray-check=ladder]')
        box.check()
        self.q('#ds-list-search').fill('靴子')
        expect(self.q('[data-tray-preview]')).to_be_disabled()
        self.q('#ds-list-search').fill('')
        box.check()
        self.js("()=>{__F.read_items.items[0].slot='0x66390';return CTWLive.refresh()}")
        expect(box).not_to_be_checked()
        box.check()
        self.js("()=>{__F.connection_status.world_session='f'.repeat(64);return CTWLive.refresh()}")
        expect(box).not_to_be_checked()
        self.js("()=>{__F.read_items.items[0].name_en='renamed';return CTWLive.refresh()}")
        expect(box).to_be_disabled()
        expect(self.q('#ds-tray-rows')).to_contain_text('本局未找到')
        self.assertFalse(self.calls(PREVIEW)+self.calls(APPLY))

    def test_picker_is_paged_and_adding_does_not_select(self):
        self.open('items','dismantle')
        expect(self.q('[data-tray-add]')).to_have_count(50)
        self.q('#ds-pick-pages [data-list-page=next]').click()
        self.q('[data-tray-add=extra_92]').click()
        self.q('#ds-empty-items').check()
        self.q('#ds-pick-search').fill('空库存')
        self.q('[data-tray-add=empty]').click()
        expect(self.q('[data-tray-check=empty]')).to_be_disabled()
        expect(self.q('[data-tray-check]:checked')).to_have_count(0)
        self.q('#ds-select-page').check()
        expect(self.q('[data-tray-check]:checked')).to_have_count(1)
        self.q('[data-tray-clear]').click()
        expect(self.q('[data-tray-preview]')).to_be_disabled()
        self.assertFalse(self.calls(PREVIEW)+self.calls(APPLY))

    def test_only_checked_ids_across_saved_list_pages_enter_preview(self):
        saved=['ladder']+['extra_'+str(i) for i in range(49)]+['boot','locked','missing']
        self.p.add_init_script("localStorage.setItem('ctw.inventory.disassembly.v1',JSON.stringify("+json.dumps(saved)+"));")
        self.open('items','dismantle')
        expect(self.q('[data-tray-check]')).to_have_count(50)
        expect(self.q('[data-tray-check]:checked')).to_have_count(0)
        self.q('[data-tray-check=ladder]').check()
        self.q('#ds-tray-pages [data-list-page=next]').click()
        expect(self.q('[data-tray-check]')).to_have_count(3)
        expect(self.q('[data-tray-check=missing]')).to_be_disabled()
        expect(self.q('[data-tray-check=locked]')).to_be_disabled()
        self.q('#ds-select-page').check()
        expect(self.q('#ds-selection')).to_have_text('已选 2 项')
        self.q('[data-tray-preview]').click()
        expect(self.q('[data-ds-qty]')).to_have_count(2)
        self.assertCountEqual([r['name_en'] for r in self.calls(PREVIEW)[-1]['rows']],['ladder','boot'])
        self.q('#inventory-dismantle .ds-footer [data-ds-close]').click()
        self.assertFalse(self.calls(APPLY))

    def test_category_assignment_search_restore_and_errors(self):
        self.open()
        for i in (0,1):
            self.q(f'[data-item="{i}"] input[data-check]').check()
        self.q('[data-bulk-category]').click()
        pick=self.q('#bulk-category-select')
        pick.select_option('create')
        value='防具 <材料>'
        self.q('#category-inline').fill(value)
        self.q('[data-save-category]').click()
        expect(self.q('#category-editor')).to_have_count(0)
        self.q('#item-category-filter').select_option(value)
        expect(self.q('#items-body [data-item]')).to_have_count(2)
        self.q('[data-item="1"] .item-type').click()
        expect(pick).to_have_value('value:'+value)
        pick.select_option('auto')
        self.q('[data-save-category]').click()
        expect(self.q('[data-item="1"] .item-type')).to_have_text('工具')
        expect(self.q('[data-item="0"] .item-type')).to_have_text(value)
        self.assertEqual(self.calls('save_item_categories'),[
           dict(item_ids=['ladder','boot'],category=value),dict(item_ids=['boot'],category='')])
        self.q('#item-inspector [data-edit-category]').click()
        self.js('window.rejectCategory=true')
        pick.select_option('value:常用材料')
        self.q('[data-save-category]').click()
        expect(self.q('#category-result')).to_have_text('本地配置只读')
        expect(self.q('[data-save-category]')).to_be_enabled()
        self.assertFalse(self.calls('modify_item_qty'))

    def test_real_coordinates_cross_lane_arrows_and_terminal_markers(self):
        locations=[('library_craft','生产率',0,0,[],[]),('wood','基本木工',1,0,[],['armor']),
          ('armor','基本盔甲',2,0,['wood','advanced'],[]),('iron','基本炼铁',1,1,['light'],['advanced']),
          ('advanced','进阶炼铁',2,1,['iron'],['armor']),('light','基本照明',1,2,[],['iron']),
          ('tools','基本工具制作',1,3,[],[]),('last','末端',5,1,[],[])]
        nodes=[dict(id=k,title=t,x=x,y=y,index=x,group=y,state=1,state_text='可研究',progress=.23,
                    parents=parents,children=children) for k,t,x,y,parents,children in locations]
        self.data['get_tech_tree'].update(count=len(nodes),completed=0,nodes=nodes)
        self.open('items','tech')
        expect(self.q('.tb-links g')).to_have_count(4)
        expect(self.q('.tb-links [data-from="5"][data-to="3"]')).to_have_count(1)
        expect(self.q('.tb-links [data-from="0"]')).to_have_count(0)
        expect(self.q('.tb-links [data-to="7"]')).to_have_count(0)
        self.q('[data-tech-node="2"]').click()
        expect(self.q('.tb-neighbors button')).to_have_count(2)
        self.q('[data-tech-neighbor="4"]').click()
        expect(self.q('.tech-side h2')).to_have_text('进阶炼铁')
        self.q('#tech-filter').fill('末端')
        expect(self.q('[data-tech-node]')).to_have_count(1)
        expect(self.q('[data-tech-node="7"]')).to_be_in_viewport()
        expect(self.q('.tech-side h2')).to_have_text('末端')
        self.q('#tech-filter').fill('')
        self.q('[data-tech-node="3"]').focus()
        self.p.keyboard.press('ArrowDown')
        expect(self.q('.tech-side h2')).to_have_text('基本照明')
        self.assertFalse(self.calls('set_tech_node_state'))
        for w,h in [(1280,760),(1600,1000)]:
            self.p.set_viewport_size(dict(width=w,height=h))
            self.p.wait_for_function("()=>{const g=document.querySelector('.tech-tree-grid');return g.clientHeight+1>=g.scrollHeight}")
            self.assertTrue(self.js("document.querySelector('#main').scrollWidth===document.querySelector('#main').clientWidth"))

    def test_connection_reasons_retry_and_old_session_do_not_block_offline(self):
        self.data['connection_status']=dict(connected=False,reason='未找到进程 CraftWorld.exe')
        self.open('overview')
        expect(self.q('#cn-title')).to_have_text('未找到游戏进程')
        expect(self.q('.overview-stats')).to_be_hidden()
        for reason,label in [('OpenProcess refused (os error 5)','没有权限读取游戏进程'),
                             ('读不到主模块基址','游戏进程正在准备'),
                             ('OpenProcess failed (os error 87)','无法打开游戏进程'),
                             ('其他异常 <button>','连接游戏失败')]:
            self.js('reason=>{__F.connection_status.reason=reason;return CTWLive.refresh()}',reason)
            expect(self.q('#cn-title')).to_have_text(label)
            expect(self.q('#connection-alert details button')).to_have_count(0)
        self.js("()=>{__F.connection_status={connected:true,pid:123,build:27594712,writable:true,issue:'world_pending'};return CTWLive.refresh()}")
        expect(self.q('#cn-title')).to_have_text('等待进入存档地图')
        self.go('saves')
        expect(self.q('#connection-alert')).to_have_count(0)
        self.go('overview')
        self.js('status=>__F.connection_status=status',LIVE)
        self.q('[data-connection-retry]').click()
        expect(self.q('#ov-gold')).to_have_text('0')
        expect(self.q('#connection-alert')).to_have_count(0)
        self.js("()=>{__F.get_tech_tree={ok:false,error:'科技表读取失败'};return CTWLive.refresh()}")
        expect(self.q('#cn-title')).to_have_text('部分数据读取失败')
        expect(self.q('#connection-alert details')).to_contain_text('科技表读取失败')
        expect(self.q('#ov-gold')).to_be_visible()
        self.js("()=>{__F.connection_status={connected:false,reason:'未找到进程 CraftWorld.exe'};return CTWLive.refresh()}")
        expect(self.q('#ov-gold')).to_be_hidden()
        self.assertFalse(self.calls('heal_all_dwarves'))

    def test_timeout_stale_reply_missing_pid_and_version_recovery(self):
        self.open('overview')
        expect(self.q('#ov-gold')).to_be_visible()
        # Advance only the desktop connection timeout, leave all refresh timers intact.
        self.js("""async()=>{
            const schedule=window.setTimeout;
            __defer.connection_status=true;
            window.setTimeout=(fn,delay,...args)=>schedule(fn,delay===12000?20:delay,...args);
            try{await CTWLive.refresh()}
            finally{window.setTimeout=schedule;__defer.connection_status=false}
        }""")
        expect(self.q('#cn-title')).to_have_text('游戏连接检查超时')
        expect(self.q('#ov-gold')).to_be_hidden()
        self.js("()=>{__F.connection_status={connected:true,pid:0};return CTWLive.refresh()}")
        expect(self.q('#cn-title')).to_have_text('无法连接桌面服务')
        self.js("()=>{__pending.connection_status[0].resolve({connected:true,pid:99})}")
        expect(self.q('#cn-title')).to_have_text('无法连接桌面服务')
        self.js("()=>{__F.connection_status={connected:true,pid:123,issue:'unrecognized',writable:false};return CTWLive.refresh()}")
        expect(self.q('#cn-title')).to_have_text('未识别当前游戏版本')
        self.js("()=>{__F.connection_status={connected:true,pid:123,issue:'world_unavailable',writable:true,build:27594712};return CTWLive.refresh()}")
        expect(self.q('#cn-title')).to_have_text('未能读取当前地图')
        self.js("s=>__F.connection_status=s",LIVE)
        self.q('[data-connection-retry]').click()
        expect(self.q('#connection-alert')).to_have_count(0)
        expect(self.q('#ov-gold')).to_be_visible()
        self.assertFalse(self.calls('modify_item_qty')+self.calls('heal_all_dwarves'))

    def test_catalog_routes_and_global_search_use_player_entries(self):
        self.open('features')
        features=json.loads((APP/'player-features.json').read_text('utf8'))['features']
        expect(self.q('.launch-card')).to_have_count(len(features))
        self.assertEqual(len({row['id'] for row in features}),len(features))
        expect(self.q('#launcher-count')).to_have_text(str(len(features)))
        for row in features:
            self.q('[data-feature-id="'+row['id']+'"]').click()
            self.assertEqual(self.js('[state.page,state.v2View]'),[row['page'],row['view']])
            expect(self.q('#main h1')).to_be_visible()
            self.assertFalse(self.q('#overlay-root .dialog').count(),row['id'])
            self.js("navigate('features')")
        self.p.keyboard.press('Control+k')
        self.q('#v2-command-search').fill('分解清单')
        self.q('#v2-command-results [data-feature-id=dismantle]').click()
        expect(self.q('#ds-list')).to_be_visible()
        self.p.keyboard.press('Control+k')
        self.q('#v2-command-search').fill('梯子')
        self.q('[data-find-inventory]').click()
        expect(self.q('#item-search')).to_have_value('梯子')
        expect(self.q('#items-body [data-item]')).to_have_count(1)
        self.assertFalse(self.calls('get_port_status')+self.calls('stage_update')+self.calls('check_for_update'))

    def test_window_buttons_drag_and_resize_survive_removal_of_debug_panel(self):
        self.open('features')
        self.q('.topbar').dispatch_event('mousedown',{'button':0})
        self.q('[data-shell=resize-layer] div').first.dispatch_event('mousedown',{'button':0})
        for k in ('min','max','close'):
            self.q('[data-wc='+k+']').click()
        for cmd in ('start_drag','start_resize','minimize_window','toggle_maximize_window','close_window'):
            self.assertEqual(len(self.calls(cmd)),1,cmd)
        self.assertFalse(self.calls("heal_all_dwarves"))

    def test_no_internal_commands_or_manual_tools_in_desktop_ui(self):
        self.open('tools','diagnostics')
        self.p.keyboard.press('Control+Alt+i')
        self.q('.top-mode').click()
        expect(self.q('#diagnostic-summary')).to_be_visible()
        expect(self.q('#ipc-panel,.diag-tools,#diagnostic-extra')).to_have_count(0)
        self.go('tools','updates')
        expect(self.q('#update-trust')).to_contain_text('未配置签名')
        expect(self.q('[data-v2=stage-update]')).to_be_disabled()
        expect(self.q('[data-v2=apply-staged-update]')).to_be_disabled()
        self.assertFalse(self.calls('check_for_update')+self.calls('heal_all_dwarves'))
        html=(APP/'dist/index.html').read_text('utf8')
        for term in ['手动测试工具','IPC 诊断','get_port_status','data-update-trial','历史清单','工程验收','示例操作','跨版本验证','演示完成','自检按钮']:
            self.assertNotIn(term,html)
        handler=(APP/'src-tauri/src/main.rs').read_text('utf8').split('fn desktop_builder()')[1].split('])')[0]
        for name in ['install_code_cave_probe','hook_personal_skill_add','probe_code_patch','structure_selftest',
                     'get_port_status','export_port_summary','rehearse_update','run_stable_baseline_regression']:
            self.assertNotIn(name,handler)


if __name__=='__main__':
    unittest.main()
