package org.neuzot.dial;

import android.app.*;
import android.content.*;
import android.hardware.input.InputManager;
import android.os.Bundle;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.util.*;
import java.util.concurrent.*;

public class Main extends Activity implements InputManager.InputDeviceListener {
    private static final String[] SLOTS = {"시계 방향","반시계 방향","다이얼 누름",
        "버튼 1","버튼 2","버튼 3","버튼 4","버튼 5","버튼 6","버튼 7"};
    private static final String[] ACTIONS = {"전송 안 함","음량 +","음량 −","음소거 전환","이전 곡","재생 / 일시정지","다음 곡"};
    private final ThreadPoolExecutor worker = new ThreadPoolExecutor(1,1,0,TimeUnit.SECONDS,
        new ArrayBlockingQueue<Runnable>(12));
    private final Button[] slots = new Button[10], choices = new Button[10];
    private InputManager manager;
    private LinearLayout page;
    private Button device, toggle;
    private TextView last, network, detected, delivered;
    private TransferStatus status;
    private Button rotation, moveMute;
    private boolean resumed;
    private CheckBox lockedMode;
    private TextView lockedCounts;
    private EditText host, secret;
    private InputDevice selected;
    private Mapping map;
    private SharedPreferences prefs;
    private int learning = -1, count;
    private volatile Wire wire;
    private Scanner scanner;
    private int verification;
    private boolean pendingScan;

    private TextView label(String text, int size) {
        TextView v = new TextView(this);
        v.setText(text);
        v.setTextSize(size);
        v.setPadding(0,16,0,12);
        page.addView(v);
        return v;
    }

    private Button button(LinearLayout parent, String title, View.OnClickListener listener) {
        Button b = new Button(this);
        b.setText(title);
        b.setAllCaps(false);
        b.setOnClickListener(listener);
        if (parent == page) parent.addView(b, -1, -2);
        else parent.addView(b,new LinearLayout.LayoutParams(0,-2,1));
        return b;
    }

    private EditText field(String hint, int type) {
        EditText v = new EditText(this);
        v.setHint(hint);
        v.setSingleLine();
        v.setInputType(type);
        v.setSaveEnabled(false);
        page.addView(v);
        return v;
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        manager = getSystemService(InputManager.class);
        ScrollView scroll = new ScrollView(this);
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        int pad = (int)(16*getResources().getDisplayMetrics().density);
        page.setPadding(pad,pad,pad,pad);
        scroll.setOnApplyWindowInsetsListener((v,i)->{
            v.setPadding(i.getSystemWindowInsetLeft(),i.getSystemWindowInsetTop(),
                i.getSystemWindowInsetRight(),i.getSystemWindowInsetBottom());
            return i;
        });
        scroll.addView(page);
        setContentView(scroll);
        label("Neuzot Dial",26);
        label("01   외부 장치 진단",19);
        device = button(page,"",v->pick());
        last = label("",15);
        last.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        rotation=button(page,"회전 진단 설정",v->new AlertDialog.Builder(this)
            .setTitle("회전 진단 · 접근성 설정")
            .setMessage("설치된 앱에서 Neuzot Dial 회전 진단을 켠 뒤 돌아와 장치를 다시 선택하세요. Android가 다른 키도 필터에 전달할 수 있습니다. 앱에서는 선택 장치의 음량 키를 진단하고, 꺼짐 전송을 켜면 잠금 중 등록한 키도 처리합니다. 다른 장치의 입력은 저장하거나 전송하지 않습니다.")
            .setPositiveButton("설정 열기",(dialog,id)->startActivity(new Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)))
            .setNegativeButton("취소",null).show());
        moveMute=button(page,"K164 음소거를 다이얼 누름으로 이동",v->{
            if (!map.misplacedMute()) return;
            stopSending();
            learning=-1;
            map.signals[2]=map.signals[0];
            map.signals[0]=null;
            prefs.edit().remove("s0").putString("s2",map.signals[2]).apply();
            refresh();
        });
        label("02   입력 등록과 PC 동작",19);
        label("왼쪽을 누른 뒤 한 번 조작하세요. 다시 누르면 취소, 길게 누르면 삭제합니다. 오른쪽에서 동작을 고르세요.",14);
        for (int i=0;i<10;i++) {
            final int n=i;
            LinearLayout row = new LinearLayout(this);
            page.addView(row,-1,-2);
            slots[i]=button(row,"",v->{
                stopSending();
                learning=learning==n ? -1 : n;
                refresh();
            });
            slots[i].setOnLongClickListener(v->{
                stopSending();
                learning=-1;
                map.signals[n]=null;
                prefs.edit().remove("s"+n).apply();
                refresh();
                return true;
            });
            choices[i]=button(row,"",v->{
                stopSending();
                learning=-1;
                refresh();
                SharedPreferences current=prefs;
                new AlertDialog.Builder(this).setTitle(SLOTS[n]).setItems(ACTIONS,(dialog,id)->{
                    if (selected==null || current!=prefs) return;
                    map.actions[n]=id;
                    prefs.edit().putInt("a"+n,id).apply();
                    refresh();
                }).show();
            });
        }
        label("03   PC 연결  ·  TCP 39170",19);
        label("연결 키는 메모리에만 유지됩니다. 화면 꺼짐 전송을 쓰려면 접근성에서 회전 진단을 켜세요.",14);
        button(page,"PC QR 코드 스캔",v->{
            stopSending();
            learning=-1;
            refresh();
            if (checkSelfPermission(android.Manifest.permission.CAMERA)==0) openScanner();
            else requestPermissions(new String[]{android.Manifest.permission.CAMERA},42);
        });
        host=field("PC의 내부 IPv4 주소",InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        secret=field("연결 키 64자리",InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        secret.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        lockedMode=new CheckBox(this);
        lockedMode.setText("화면 꺼짐·잠금 중에도 PC 제어");
        lockedMode.setSaveEnabled(false);
        page.addView(lockedMode);
        label("켜면 잠금 중에도 이 장치로 PC를 조작할 수 있습니다. 잠금 해제 후 다른 앱에서는 전송하지 않습니다. 종료하려면 전송 중지를 누르세요.",14);
        toggle=button(page,"",v->{
            if (wire!=null) {stopSending();return;}
            try {
                Wire client=new Wire(host.getText().toString().trim(),secret.getText().toString().trim());
                learning=-1;
                refresh();
                verify(client,null);
            } catch (Exception e) {network.setText("내부 IPv4 주소와 64자리 16진수 키를 확인하세요.");}
        });
        network=label("",15);
        network.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        detected=label("",15);
        delivered=label("",15);
        lockedCounts=label("",15);
        lockedCounts.setVisibility(View.GONE);
        resolveDial();
    }

    private void openScanner() {
        pendingScan=false;
        scanner=new Scanner(this);
        scanner.show();
    }

    @Override public void onRequestPermissionsResult(int request,String[] permissions,int[] grants) {
        super.onRequestPermissionsResult(request,permissions,grants);
        if (request!=42) return;
        if (grants.length==0 || grants[0]!=0) {
            network.setText("카메라 권한이 필요합니다. 주소와 키를 직접 입력할 수도 있습니다.");
            return;
        }
        if (resumed) openScanner();
        else pendingScan=true;
    }

    void verifyPairing(Pairing pairing) {
        host.setText("");
        secret.setText("");
        verify(pairing.client,pairing);
    }

    private void verify(Wire client, Pairing pairing) {
        int attempt=++verification;
        lockedMode.setEnabled(false);
        host.setEnabled(false);
        secret.setEnabled(false);
        toggle.setEnabled(false);
        network.setText(client.address.getAddress().getHostAddress()+" · PC 연결 및 인증 확인 중…");
        detected.setText("");
        delivered.setText("");
        worker.execute(()->{
            try {
                client.send(0);
                runOnUiThread(()->{
                    if (verification!=attempt) return;
                    if (pairing!=null) {
                        stopSending();
                        host.setText(pairing.host);
                        secret.setText(pairing.secret);
                        refresh();
                        network.setText(selected==null ? "PC 인증 완료 · 위에서 장치를 선택하고 전송을 시작하세요."
                            : "PC 인증 완료 · PC 전송 시작을 누르세요.");
                        return;
                    }
                    if (lockedMode.isChecked() && !RotationService.start(client,selected,map)) {
                        stopSending();
                        network.setText("꺼짐 전송 준비 실패 · 회전 진단 접근성 서비스와 장치 연결을 확인하세요.");
                        return;
                    }
                    activate(client);
                    delivered.post(()->{
                        if (wire==client) delivered.requestRectangleOnScreen(
                            new android.graphics.Rect(0,0,delivered.getWidth(),delivered.getHeight()));
                    });
                });
            } catch (Exception failure) {
                runOnUiThread(()->{
                    if (verification!=attempt) return;
                    stopSending();
                    network.setText(TransferStatus.error(failure));
                });
            }
        });
    }

    private void activate(Wire client) {
        status=new TransferStatus();
        wire=client;
        host.setEnabled(false);
        secret.setEnabled(false);
        lockedMode.setEnabled(false);
        toggle.setEnabled(true);
        toggle.setText("전송 중지");
        network.setText("PC 인증 완료 · "+client.address.getAddress().getHostAddress());
        detected.setText("앱 화면 입력 감지 0건");
        delivered.setText(status.summary());
        showLocked(RotationService.current());
    }

    void showLocked(LockedSession session) {
        if (session!=null && session.client==wire) {
            lockedCounts.setVisibility(View.VISIBLE);
            lockedCounts.setText(session.summary());
        }
    }

    private SharedPreferences registration() {
        return getSharedPreferences("registered-dial",MODE_PRIVATE);
    }

    static int resolveId(InputManager manager, String descriptor) {
        ArrayList<DialRegistry.Device> devices=new ArrayList<>();
        for (int id:manager.getInputDeviceIds()) {
            InputDevice d=manager.getInputDevice(id);
            if (d!=null) devices.add(new DialRegistry.Device(id,d.getDescriptor(),d.isExternal(),d.isVirtual()));
        }
        return DialRegistry.resolve(descriptor,devices.toArray(new DialRegistry.Device[0]));
    }

    private static boolean matches(InputDevice d, String descriptor) {
        return d!=null && DialRegistry.eligible(d.getId(),d.isExternal(),d.isVirtual())
            && descriptor!=null && descriptor.equals(d.getDescriptor());
    }

    private void resolveDial() {
        String descriptor=registration().getString("descriptor",null);
        int id=resolveId(manager,descriptor);
        InputDevice current=id>0 ? manager.getInputDevice(id) : null;
        if (!matches(current,descriptor)) current=null;
        if (current!=null && matches(selected,descriptor) && selected.getId()==id) {
            selected=current;
            device.setText(current.getName()+"  #"+id+" · 변경");
            return;
        }
        if (map==null || selected!=null || current!=null) select(current);
        if (current==null) last.setText(descriptor==null ? "D100H를 선택하세요."
            : id<0 ? "같은 장치가 여러 개입니다. 하나만 연결하고 다시 선택하세요." : "등록한 다이얼 연결 대기 중");
    }

    private void pick() {
        ArrayList<InputDevice> items = new ArrayList<>();
        ArrayList<String> names = new ArrayList<>();
        for (int id:manager.getInputDeviceIds()) {
            InputDevice d=manager.getInputDevice(id);
            if (d!=null && DialRegistry.eligible(id,d.isExternal(),d.isVirtual()) && d.getDescriptor()!=null && !d.getDescriptor().trim().isEmpty()) {
                items.add(d);
                names.add(d.getName()+"  #"+id);
            }
        }
        AlertDialog.Builder picker=new AlertDialog.Builder(this).setTitle("진단할 장치 선택");
        if (items.isEmpty()) picker.setMessage("외부 장치가 없습니다. Bluetooth 연결 후 다시 누르세요.");
        else picker.setItems(names.toArray(new String[0]),(dialog,i)->{
            InputDevice choice=items.get(i);
            String descriptor=choice.getDescriptor();
            int id=resolveId(manager,descriptor);
            if (id!=choice.getId()) {
                last.setText(id<0 ? "같은 장치가 여러 개입니다. 하나만 연결하고 다시 선택하세요."
                    : "장치가 변경되었습니다. 다시 선택하세요.");
                return;
            }
            registration().edit().putString("descriptor",descriptor).apply();
            resolveDial();
        });
        if (registration().contains("descriptor")) picker.setNeutralButton("등록 해제",(dialog,i)->{
            registration().edit().remove("descriptor").apply();
            resolveDial();
        });
        picker.setNegativeButton("취소",null).show();
    }

    private void select(InputDevice d) {
        stopSending();
        selected=d;
        count=0;
        learning=-1;
        map=new Mapping();
        prefs=null;
        if (d!=null) {
            prefs=getSharedPreferences("dial-"+UUID.nameUUIDFromBytes(d.getDescriptor().getBytes(java.nio.charset.StandardCharsets.UTF_8)),0);
            for (int i=0;i<10;i++) {
                map.signals[i]=prefs.getString("s"+i,null);
                map.actions[i]=prefs.getInt("a"+i,map.actions[i]);
            }
        }
        device.setText(d==null?"외부 장치 선택":d.getName()+"  #"+d.getId()+" · 변경");
        last.setText(d==null?"D100H를 선택하세요.":"선택한 장치에서 입력을 기다리는 중");
        refresh();
    }

    private void refresh() {
        if (resumed) RotationService.attach(this);
        moveMute.setVisibility(map.misplacedMute()?View.VISIBLE:View.GONE);
        toggle.setEnabled(selected!=null);
        for (int i=0;i<10;i++) {
            slots[i].setEnabled(selected!=null);
            choices[i].setEnabled(selected!=null);
            slots[i].setText(SLOTS[i]+"\n"+(learning==i?"입력 대기…":map.signals[i]==null?"등록":map.signals[i]));
            choices[i].setText(ACTIONS[map.actions[i]]);
        }
    }

    private void stopSending() {
        verification++;
        Wire old=wire;
        wire=null;
        RotationService.stop(old);
        lockedMode.setEnabled(true);
        lockedCounts.setVisibility(View.GONE);
        worker.getQueue().clear();
        host.setEnabled(true);
        secret.setEnabled(true);
        toggle.setEnabled(selected!=null);
        toggle.setText("PC 전송 시작");
        detected.setText("");
        delivered.setText("");
        network.setText("진단만 사용 중");
    }

    private boolean accepts(InputEvent e) {
        if (selected==null || selected.getId()!=e.getDeviceId()) return false;
        InputDevice d=e.getDevice();
        return d!=null && Mapping.accepts(selected.getId(),d.getId(),d.isExternal(),d.isVirtual(),
            selected.getDescriptor().equals(d.getDescriptor()))
            && resolveId(manager,selected.getDescriptor())==selected.getId();
    }

    boolean rotationReady() {
        return resumed && hasWindowFocus() && selected!=null;
    }

    void rotationStatus(boolean connected, boolean active) {
        if (!connected && wire!=null && lockedMode.isChecked()) {
            stopSending();
            network.setText("접근성 연결이 끊겨 전송을 중지했습니다.");
        }
        rotation.setText(!connected ? "회전 진단 켜기 · 접근성 설정" :
            active ? "회전 진단 · 필터 요청 중" : "회전 진단 연결됨 · 장치 선택 대기");
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (resumed) RotationService.attach(this);
    }

    boolean receiveRotation(KeyEvent e) {
        if (!Mapping.volumeKey(e.getKeyCode()) || !accepts(e)) return false;
        if (e.getAction()!=KeyEvent.ACTION_DOWN && e.getAction()!=KeyEvent.ACTION_UP) return false;
        handleKey(e,"회전 진단 · ");
        return true;
    }

    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        if (!accepts(e)) return super.dispatchKeyEvent(e);
        handleKey(e,"");
        return true;
    }

    static int modifiers(KeyEvent e) {
        return e.getMetaState() & (KeyEvent.META_CTRL_ON|KeyEvent.META_SHIFT_ON|KeyEvent.META_ALT_ON|KeyEvent.META_META_ON);
    }

    private void handleKey(KeyEvent e, String source) {
        if (e.getAction()==KeyEvent.ACTION_DOWN && !KeyEvent.isModifierKey(e.getKeyCode())) {
            if (e.getKeyCode()==0 && e.getScanCode()==0) last.setText("식별할 수 없는 키");
            else input(LockedKeys.signal(e.getKeyCode(),e.getScanCode(),modifiers(e)),source+KeyEvent.keyCodeToString(e.getKeyCode()),e.getRepeatCount()>0);
        }
    }

    @Override public boolean dispatchGenericMotionEvent(MotionEvent e) {
        if (accepts(e) && e.getActionMasked()==MotionEvent.ACTION_SCROLL) {
            for (int axis:new int[]{MotionEvent.AXIS_SCROLL,MotionEvent.AXIS_VSCROLL,MotionEvent.AXIS_HSCROLL}) {
                float value=e.getAxisValue(axis);
                if (value!=0) {
                    input("A"+axis+(value>0?"+":"−"),MotionEvent.axisToString(axis),false);
                    return true;
                }
            }
        }
        return super.dispatchGenericMotionEvent(e);
    }

    private void input(String signal,String name,boolean repeat) {
        int index=map.slot(signal);
        String info=(++count)+" · "+name+" · "+signal;
        if (learning>=0 && !repeat) {
            int n=learning;
            learning=-1;
            int old=map.learn(n,signal);
            if (old>=0 && old!=n) info+=" · 중복 신호 ("+SLOTS[old]+")";
            else {
                prefs.edit().putString("s"+n,signal).apply();
                info+=" · "+SLOTS[n]+" 등록됨";
            }
            refresh();
            Toast.makeText(this,info,Toast.LENGTH_SHORT).show();
            last.setText(info);
            return;
        }
        last.setText(info+(index<0?" · 미등록":" · "+SLOTS[index])+(repeat?" · 반복":""));
        Wire client=wire;
        if (client==null) return;
        int action=index<0 ? 0 : map.actions[index];
        detected.setText(status.input(signal,index<0 ? null : SLOTS[index],action,repeat));
        if (action==0 || (repeat && action>2)) return;
        long time=android.os.SystemClock.elapsedRealtime();
        try {
            worker.execute(()->{
                if (wire!=client) return;
                if (android.os.SystemClock.elapsedRealtime()-time>900) {
                    runOnUiThread(()->skipped(client));
                    return;
                }
                try {
                    int result=client.send(action);
                    runOnUiThread(()->{
                        if (wire!=client) return;
                        status.reply(ACTIONS[action],result);
                        delivered.setText(status.summary());
                    });
                } catch (Exception e) {
                    runOnUiThread(()->{
                        if (wire==client) {
                            CharSequence latest=detected.getText();
                            stopSending();
                            network.setText(TransferStatus.error(e));
                            detected.setText(latest);
                            delivered.setText("전송 중단 · 마지막 요청 결과 미확인\n"+status.summary());
                        }
                    });
                }
            });
        } catch (RejectedExecutionException busy) {skipped(client);}
    }

    private void skipped(Wire client) {
        if (wire!=client) return;
        status.skip();
        delivered.setText(status.summary());
    }

    @Override protected void onResume() {
        super.onResume();
        resumed=true;
        manager.registerInputDeviceListener(this,null);
        resolveDial();
        LockedSession session=RotationService.current();
        if (session!=null && (selected==null || selected.getId()!=session.device.getId()
                || !matches(selected,session.device.getDescriptor()))) {
            RotationService.stop(session.client);
            session=null;
        }
        if (session!=null && wire!=session.client) {
            lockedMode.setChecked(true);
            host.setText(session.client.address.getAddress().getHostAddress());
            activate(session.client);
        } else if (session==null && wire!=null) {
            stopSending();
            network.setText("장치 또는 접근성 연결이 끊겨 전송을 중지했습니다.");
        }
        RotationService.attach(this);
        showLocked(session);
        if (pendingScan) openScanner();
    }

    @Override protected void onPause() {
        resumed=false;
        if (scanner!=null) {scanner.dismiss();scanner=null;}
        RotationService.detach(this);
        manager.unregisterInputDeviceListener(this);
        LockedSession session=RotationService.current();
        if (isFinishing() || session==null || session.client!=wire) select(null);
        super.onPause();
    }

    @Override protected void onDestroy() {
        if (isFinishing()) RotationService.stop(wire);
        wire=null;
        worker.shutdownNow();
        super.onDestroy();
    }
    public void onInputDeviceRemoved(int id) {resolveDial();}
    public void onInputDeviceChanged(int id) {resolveDial();}
    public void onInputDeviceAdded(int id) {resolveDial();}
}
