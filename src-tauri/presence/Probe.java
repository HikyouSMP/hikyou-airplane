package org.bukkit;

import org.bukkit.entity.Player;
import io.hikyou.Presence;

// A deliberately nameless world. Only the namespaced dimension key exists.
public final class Probe {
    static Player player(String name, String dimension) {
        return new Player() {
            public String getName() { return name; }
            public Location getLocation() {
                return new Location() {
                    public World getWorld() { return () -> new NamespacedKey(dimension); }
                    public double getX() { return -12.5; }
                    public double getZ() { return 3.5; }
                    public float getYaw() { return 90; }
                };
            }
        };
    }
    public static void main(String[] args) {
        Presence adapter = new Presence();
        adapter.run();
        Bukkit.players.add(player("Kai", "minecraft:overworld"));
        Bukkit.players.add(player("Sam", "minecraft:the_nether"));
        Bukkit.players.add(player("Ren", "minecraft:the_end"));
        adapter.run();
        Bukkit.players.clear();
        adapter.run();
    }
}
