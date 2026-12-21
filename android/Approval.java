package org.neuzot.dial;

import android.app.*;
import android.content.*;
import android.net.Uri;
import android.provider.Settings;

public final class Approval extends BroadcastReceiver {
    interface Answer {void answer(String profileId,long token,boolean allow);}
    private static final String CHANNEL="pc-approval";
    private static final int ID=39170;
    // Only the current service instance can receive answers, never a restarted process.
    private static Approval current;
    private Context context;
    private NotificationManager notifications;
    private Answer listener;
    private String profile;
    private long pending;

    public Approval() {} // Explicit manifest receiver.

    Approval(Context context,Answer listener) {
        this.context=context.getApplicationContext();
        this.listener=listener;
        notifications=context.getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(new NotificationChannel(CHANNEL,"PC 연결 승인",
            NotificationManager.IMPORTANCE_DEFAULT));
        current=this;
        cancel();
    }

    boolean available() {
        NotificationChannel channel=notifications.getNotificationChannel(CHANNEL);
        return notifications.areNotificationsEnabled() && channel!=null
            && channel.getImportance()!=NotificationManager.IMPORTANCE_NONE;
    }

    Intent settings() {
        return new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            .putExtra(Settings.EXTRA_APP_PACKAGE,context.getPackageName());
    }

    private PendingIntent action(boolean allow) {
        Intent intent=new Intent(context,Approval.class)
            .setData(Uri.parse("neuzot://approval/"+profile+"/"+pending+"/"+allow))
            .putExtra("profile",profile).putExtra("token",pending).putExtra("allow",allow);
        return PendingIntent.getBroadcast(context,0,intent,PendingIntent.FLAG_IMMUTABLE);
    }

    void show(String profileId,long token) {
        if (current!=this || token==0 || (pending==token && profileId.equals(profile))) return;
        cancel();
        profile=profileId;
        pending=token;
        if (!available()) return;
        Notification notification=new Notification.Builder(context,CHANNEL)
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setContentTitle("선택한 PC에 연결할까요?")
            .setContentText("현재 네트워크를 떠날 때까지 허용합니다.")
            .setContentIntent(PendingIntent.getActivity(context,0,new Intent(context,Main.class)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP),PendingIntent.FLAG_IMMUTABLE))
            .addAction(new Notification.Action.Builder(null,"허용",action(true)).build())
            .addAction(new Notification.Action.Builder(null,"거절",action(false)).build())
            .build();
        try {notifications.notify(ID,notification);}
        catch (SecurityException ignored) {} // Permission changed. In-app answer remains available.
    }

    public void onReceive(Context context,Intent intent) {
        Approval owner=current;
        long token=intent.getLongExtra("token",0);
        if (owner==null || token==0 || owner.pending!=token
            || !owner.profile.equals(intent.getStringExtra("profile"))) return;
        String id=owner.profile;
        owner.cancel();
        owner.listener.answer(id,token,intent.getBooleanExtra("allow",false));
    }

    void cancel() {
        if (current!=this) return;
        pending=0;
        profile=null;
        notifications.cancel(ID);
    }

    void close() {
        cancel();
        if (current==this) current=null;
    }
}
