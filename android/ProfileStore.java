package org.neuzot.dial;

import java.util.*;
import org.neuzot.dial.ControlPolicy.Policy;

// All edits run on the main thread. Storage returns a detached snapshot.
final class ProfileStore {
    interface Storage {
        Map<String,String> read();
        void write(Map<String,String> data);
    }
    interface Keys {
        void put(String id,byte[] key);
        void delete(String id);
    }

    static final class Profile {
        final String id,name,host;
        final Policy policy;
        Profile(String id,String data) {
            this.id=id;
            String[] fields=data.split(":",3);
            policy=Policy.valueOf(fields[0]);
            host=fields[1];
            name=fields[2];
        }
    }

    private static final String SELECTED="selected", PREFIX="pc:";
    private final Storage storage;
    private final Keys keys;

    ProfileStore(Storage storage,Keys keys) {
        this.storage=storage;
        this.keys=keys;
    }

    Profile selected() {
        Map<String,String> data=storage.read();
        String id=data.get(SELECTED);
        String value=data.get(PREFIX+id);
        return id==null || value==null ? null : new Profile(id,value);
    }

    List<Profile> all() {
        List<Profile> profiles=new ArrayList<>();
        for (Map.Entry<String,String> e:storage.read().entrySet()) {
            if (e.getKey().startsWith(PREFIX))
                profiles.add(new Profile(e.getKey().substring(PREFIX.length()),e.getValue()));
        }
        profiles.sort(Comparator.comparing(p->p.name));
        return profiles;
    }

    // Only after successful authentication and explicit consent. Never reuse an alias.
    void register(String name,String host,Policy policy,byte[] key) {
        String id=UUID.randomUUID().toString();
        Map<String,String> data=storage.read();
        data.put(PREFIX+id,policy+":"+host+":"+name);
        data.put(SELECTED,id);
        try {
            keys.put(id,key);
            storage.write(data);
        } catch (RuntimeException error) {
            keys.delete(id);
            throw error;
        } finally {Arrays.fill(key,(byte)0);}
    }

    void save(String id,String name,String host,Policy policy) {
        Map<String,String> data=storage.read();
        data.put(PREFIX+id,policy+":"+host+":"+name);
        storage.write(data);
    }

    void select(String id) {
        Map<String,String> data=storage.read();
        if (!data.containsKey(PREFIX+id)) throw new IllegalArgumentException();
        data.put(SELECTED,id);
        storage.write(data);
    }

    void remove(String id) {
        Map<String,String> data=storage.read();
        keys.delete(id);
        data.remove(PREFIX+id);
        if (id.equals(data.get(SELECTED))) data.remove(SELECTED);
        storage.write(data);
    }
}
