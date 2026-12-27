package polaris.hotel.rooms;

import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.anyBoolean;
import static org.mockito.ArgumentMatchers.anyInt;
import static org.mockito.ArgumentMatchers.anyString;
import static org.mockito.Mockito.*;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.time.Duration;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import org.mockito.MockedStatic;
import polaris.Emulator;
import polaris.core.ConfigurationManager;
import polaris.hotel.GameEnvironment;
import polaris.hotel.gameclients.GameClient;
import polaris.hotel.guilds.Guild;
import polaris.hotel.guilds.GuildManager;
import polaris.hotel.navigation.*;
import polaris.hotel.permissions.Rank;
import polaris.hotel.users.*;
import polaris.messages.ClientMessage;
import polaris.messages.incoming.MessageHandler;
import polaris.messages.incoming.navigator.*;
import polaris.messages.outgoing.MessageComposer;
import polaris.messages.outgoing.navigator.NewNavigatorEventCategoriesComposer;

/** Asks the emulator's own navigator handlers, over made-up hotels, and writes down what they answer. */
public final class NavigatorOracle {
    static final Random random = new Random(20261227);
    static final Gson gson = new GsonBuilder().disableHtmlEscaping().create();
    static final int NOW = 1_800_000_000;
    static final String[] WORDS = {
        "Lab", "wired", "Wired lab", "Collaboration", "(Café)", "trade.room", "50% off", "a_b", "ÉCOLE", "lab-2",
        "x", "Zoo", "the lab", "über", "Straße", "日本"
    };
    static final String[] TAGS = {"", "fun", "fun;Trade", ";fun;;lab;", "a_b;50%", "ÉCOLE", ";"};
    static final RoomState[] STATES = RoomState.values();

    static final class R {
        int id, owner, people, max, score, category, group;
        String name, description, ownerName, state, tags, groupName, badge, eventTitle, eventText;
        boolean active, isPublic;
        int eventUntil;
        transient Room room;
    }

    static final class C {
        int id, minRank, max, order;
        String caption, saved;
    }

    static final class P {
        int id, order;
        String name;
        boolean thumbnails;
        List<Integer> rooms = new ArrayList<>();
    }

    static final class M {
        String category;
        boolean thumbnails, collapsed;
    }

    static final class W {
        int now = NOW, user, rank;
        boolean entersAny, ownsAny;
        int popular, perCategory, listType, results;
        boolean popularPublics;
        int[] window;
        boolean openSearches;
        List<String[]> searches = new ArrayList<>();
        List<R> rooms = new ArrayList<>();
        List<C> categories = new ArrayList<>();
        List<P> publics = new ArrayList<>();
        List<M> modes = new ArrayList<>();
        List<Integer> favourites, visited, groups, rights, friends, liked;
        List<int[]> lifted = new ArrayList<>();
        String events;
    }

    static <T> T pick(T[] of) {
        return of[random.nextInt(of.length)];
    }

    static List<Integer> some(W w) {
        List<Integer> ids = new ArrayList<>();
        for (R r : w.rooms) if (random.nextInt(4) == 0) ids.add(r.id);
        return ids;
    }

    static W world(int number) {
        W w = new W();
        w.user = 1 + random.nextInt(3);
        w.rank = 1 + random.nextInt(3);
        w.entersAny = number % 4 == 1;
        w.ownsAny = number % 4 == 3;
        w.popular = random.nextInt(3) == 0 ? 3 : 35;
        w.perCategory = random.nextInt(3) == 0 ? 2 : 10;
        w.listType = random.nextInt(4);
        w.results = new int[] {0, 2, 35, 500}[random.nextInt(4)];
        w.popularPublics = random.nextBoolean();
        w.window = new int[] {random.nextInt(500), -random.nextInt(9), 425, 535};
        w.openSearches = random.nextBoolean();
        for (int i = random.nextInt(3); i > 0; i--) w.searches.add(new String[] {"" + (i * 7), pick(WORDS), pick(WORDS)});
        for (int i = 1; i <= 4; i++) {
            C c = new C();
            c.id = i;
            c.minRank = random.nextInt(3) == 0 ? 3 : 1;
            c.caption = i == 1 ? "${navigator.flatcategory.global.BC}" : "Category " + i;
            c.saved = i == 1 ? "caption_bc" : "caption_" + i;
            c.max = 100 * i;
            c.order = random.nextInt(3);
            w.categories.add(c);
        }
        for (int i = 1; i <= 14; i++) {
            R r = new R();
            r.id = i * 3;
            r.owner = 1 + random.nextInt(4);
            r.ownerName = new String[] {"Ada", "lab", "Bo-b", "ÉCOLE"}[r.owner - 1];
            r.name = pick(WORDS);
            r.description = random.nextBoolean() ? "" : pick(WORDS) + " " + pick(WORDS);
            r.people = random.nextBoolean() ? 0 : random.nextInt(4);
            r.active = r.people > 0 || random.nextInt(3) > 0;
            r.max = 25;
            r.score = random.nextInt(5);
            r.category = 1 + random.nextInt(5);
            r.state = pick(STATES).name().toLowerCase(Locale.ROOT);
            r.tags = pick(TAGS);
            r.isPublic = random.nextInt(5) == 0;
            r.active |= r.isPublic;
            r.group = random.nextInt(3) == 0 ? 1 + random.nextInt(3) : 0;
            // Group 3 is one that is not there any more.
            r.groupName = r.group == 0 || r.group == 3 ? "" : pick(WORDS);
            r.badge = r.groupName.isEmpty() ? "" : "b0" + r.group;
            if (r.active && random.nextInt(4) == 0) {
                r.eventTitle = pick(WORDS);
                r.eventText = pick(WORDS);
                r.eventUntil = NOW + 1 + random.nextInt(9000);
            }
            w.rooms.add(r);
        }
        for (int i = 1; i <= 3; i++) {
            P p = new P();
            p.id = i;
            p.name = "Public " + i;
            p.order = random.nextInt(3);
            p.thumbnails = random.nextBoolean();
            if (i != 2) p.rooms = some(w);
            w.publics.add(p);
        }
        String[] shown = {
            "popular", "caption_2", "caption_bc", "official-root", "Public 1", "my", "favorites", "history_freq",
            "my_groups", "with_friends", "with_rights", "categories", "highest_score", "Category 3"
        };
        for (String category : shown) {
            if (random.nextInt(3) > 0) continue;
            M m = new M();
            m.category = category;
            m.thumbnails = random.nextBoolean();
            m.collapsed = random.nextBoolean();
            w.modes.add(m);
        }
        w.favourites = some(w);
        w.visited = some(w);
        w.groups = some(w);
        w.rights = some(w);
        w.friends = some(w);
        w.liked = some(w);
        w.lifted.add(new int[] {3, random.nextInt(4)});
        w.events = number % 2 == 0 ? "1,Hottest Events,false;2,Parties & Music,true;x,bad,true;3,Role Play;4,Help,TRUE" : "";
        return w;
    }

    static Room room(R r, GameEnvironment environment) throws Exception {
        Room room = mock(Room.class, withSettings().stubOnly());
        Field id = Room.class.getDeclaredField("id");
        id.setAccessible(true);
        id.set(room, r.id);
        when(room.getId()).thenReturn(r.id);
        when(room.getName()).thenReturn(r.name);
        when(room.getDescription()).thenReturn(r.description);
        when(room.getOwnerId()).thenReturn(r.owner);
        when(room.getOwnerName()).thenReturn(r.ownerName);
        when(room.getState()).thenReturn(RoomState.valueOf(r.state.toUpperCase(Locale.ROOT)));
        when(room.getUserCount()).thenReturn(r.people);
        ConcurrentHashMap<Integer, User> people = new ConcurrentHashMap<>();
        for (int i = 0; i < r.people; i++) people.put(i, mock(User.class, withSettings().stubOnly()));
        doReturn(people).when(room).getCurrentUsers();
        when(room.getUsersMax()).thenReturn(r.max);
        when(room.getScore()).thenReturn(r.score);
        when(room.getCategory()).thenReturn(r.category);
        when(room.getTags()).thenReturn(r.tags);
        when(room.isPublicRoom()).thenReturn(r.isPublic);
        when(room.getGuildId()).thenReturn(r.group);
        when(room.belongsToGuild()).thenReturn(r.group > 0);
        when(room.getGuildName()).thenReturn(r.groupName);
        when(room.gameEnvironment()).thenReturn(environment);
        when(room.currentUnixTimestamp()).thenReturn(NOW);
        when(room.isPromoted()).thenReturn(r.eventTitle != null);
        RoomPromotionManager promotions = mock(RoomPromotionManager.class, withSettings().stubOnly());
        RoomPromotion promotion =
                r.eventTitle == null ? null : new RoomPromotion(room, r.eventTitle, r.eventText, r.eventUntil, 0, 1);
        when(promotions.getPromotion()).thenReturn(promotion);
        when(promotions.getPromotedFlag()).thenReturn(promotion != null);
        when(room.getPromotionManager()).thenReturn(promotions);
        when(room.getPromotion()).thenReturn(promotion);
        doCallRealMethod().when(room).compareTo(any());
        doCallRealMethod().when(room).serialize(any());
        r.room = room;
        return room;
    }

    static ArrayList<Room> of(W w, List<Integer> ids) {
        ArrayList<Room> rooms = new ArrayList<>();
        for (int id : ids) for (R r : w.rooms) if (r.id == id) rooms.add(r.room);
        return rooms;
    }

    static ClientMessage packet(Object... fields) {
        ByteBuf body = Unpooled.buffer();
        for (Object field : fields) {
            if (field instanceof String text) {
                byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
                body.writeShort(bytes.length);
                body.writeBytes(bytes);
            } else {
                body.writeInt((Integer) field);
            }
        }
        return new ClientMessage(0, body);
    }

    static StringBuilder out = new StringBuilder();

    static void ask(String name, MessageHandler handler, GameClient client, List<String> told, String asked, Object... fields)
            throws Exception {
        told.clear();
        handler.client = client;
        handler.packet = packet(fields);
        handler.handle();
        out.append(name).append('\t').append(asked).append('\t').append(String.join(",", told)).append('\n');
    }

    public static void main(String[] arguments) throws Exception {
        out.append("""
                # Written by the emulator's own navigator handlers and composers -- do not edit by hand.
                # Tab separated. What was sent is whole frames in hex, with a comma between them.
                #
                # world, what is in a made-up hotel and who asks, as JSON: `active` is a room the emulator has at
                #   hand, `friends` the rooms friends are in, `liked` those liked best, `results`, `popular`,
                #   `perCategory` and `listType` its settings. The rest are lists of rooms by their numbers;
                # data, nothing, what a client is told that opens its navigator;
                # categories, nothing, what one is told that asks for the categories to put rooms in;
                # rooms, the tab and the text typed as JSON, what is found there, or nothing at all.
                """);
        for (int number = 0; number < 16; number++) {
            W w = world(number);
            GameEnvironment environment = mock(GameEnvironment.class, withSettings().stubOnly());
            for (R r : w.rooms) room(r, environment);
            out.append("world\t").append(gson.toJson(w)).append('\n');
            run(w, environment);
        }
        Files.writeString(Path.of(arguments[0]), out);
    }

    static void run(W w, GameEnvironment environment) throws Exception {
        List<Room> active = new ArrayList<>();
        for (R r : w.rooms) if (r.active) active.add(r.room);
        RoomSearchService search = new RoomSearchService(() -> active, Duration.ZERO);

        ConcurrentHashMap<Integer, RoomCategory> categories = new ConcurrentHashMap<>();
        for (C c : w.categories) {
            ResultSet row = mock(ResultSet.class);
            when(row.getInt("id")).thenReturn(c.id);
            when(row.getInt("min_rank")).thenReturn(c.minRank);
            when(row.getString("caption")).thenReturn(c.caption);
            when(row.getString("caption_save")).thenReturn(c.saved);
            when(row.getInt("max_user_count")).thenReturn(c.max);
            when(row.getString("public")).thenReturn("0");
            when(row.getInt("order_num")).thenReturn(c.order);
            categories.put(c.id, new RoomCategory(row));
        }

        RoomManager rooms = mock(RoomManager.class, withSettings().stubOnly());
        Field held = RoomManager.class.getDeclaredField("roomCategories");
        held.setAccessible(true);
        held.set(rooms, categories);
        doCallRealMethod().when(rooms).roomCategoriesForUser(any());
        doCallRealMethod().when(rooms).hasCategory(anyInt(), any());
        doCallRealMethod().when(rooms).getRoomCategories();
        doCallRealMethod().when(rooms).getCategory(anyInt());
        doCallRealMethod().when(rooms).getCategory(anyString());
        when(rooms.getActiveRooms()).thenAnswer(_ -> new ArrayList<>(active));
        when(rooms.getActiveRooms(anyInt())).thenAnswer(call -> {
            int category = call.getArgument(0);
            List<Room> found = new ArrayList<>();
            for (Room room : active) if (room.getCategory() == category) found.add(room);
            Collections.sort(found);
            return found;
        });
        when(rooms.getRoomsForUser(any(User.class))).thenAnswer(_ -> {
            List<Room> found = new ArrayList<>();
            for (Room room : active) if (room.getOwnerId() == w.user) found.add(room);
            return found;
        });
        when(rooms.getPublicRooms()).thenAnswer(_ -> search.publicRooms());
        when(rooms.getPopularRooms(any(User.class), anyInt()))
                .thenAnswer(call -> search.popularRooms((Integer) call.getArgument(1), w.popularPublics));
        when(rooms.getPopularRoomsByCategory(anyInt()))
                .thenAnswer(call -> search.popularRoomsByCategory(call.getArgument(0)));
        doCallRealMethod().when(rooms).getRoomsPromoted();
        when(rooms.getRoomsFavourite(any())).thenAnswer(_ -> of(w, w.favourites));
        when(rooms.getRoomsVisited(any(), anyBoolean(), anyInt())).thenAnswer(_ -> of(w, w.visited));
        when(rooms.getGroupRooms(any(), anyInt())).thenAnswer(_ -> of(w, w.groups));
        when(rooms.getRoomsWithRights(any())).thenAnswer(_ -> of(w, w.rights));
        when(rooms.getRoomsWithFriendsIn(any(), anyInt())).thenAnswer(_ -> of(w, w.friends));
        when(rooms.getTopRatedRooms(anyInt())).thenAnswer(_ -> of(w, w.liked));

        GuildManager guilds = mock(GuildManager.class, withSettings().stubOnly());
        // Each room says itself what its group is called.
        when(environment.getRoomManager()).thenReturn(rooms);
        when(environment.getGuildManager()).thenReturn(guilds);
        for (R r : w.rooms) {
            if (r.group == 0 || r.groupName.isEmpty()) continue;
            GameEnvironment own = mock(GameEnvironment.class, withSettings().stubOnly());
            GuildManager ownGuilds = mock(GuildManager.class, withSettings().stubOnly());
            Guild guild = mock(Guild.class, withSettings().stubOnly());
            when(guild.getId()).thenReturn(r.group);
            when(guild.getName()).thenReturn(r.groupName);
            when(guild.getBadge()).thenReturn(r.badge);
            when(ownGuilds.getGuild(r.group)).thenReturn(guild);
            when(own.getGuildManager()).thenReturn(ownGuilds);
            when(r.room.gameEnvironment()).thenReturn(own);
        }

        UserNavigatorWindowSettings window = new UserNavigatorWindowSettings(w.user);
        window.x = w.window[0];
        window.y = w.window[1];
        window.width = w.window[2];
        window.height = w.window[3];
        window.openSearches = w.openSearches;
        for (M m : w.modes) {
            window.addDisplayMode(
                    m.category,
                    new UserNavigatorPersonalDisplayMode(
                            m.thumbnails ? ListMode.THUMBNAILS : ListMode.LIST,
                            m.collapsed ? DisplayMode.COLLAPSED : DisplayMode.VISIBLE));
        }
        UserStats stats = mock(UserStats.class, withSettings().stubOnly());
        Field settings = UserStats.class.getDeclaredField("navigatorWindowSettings");
        settings.setAccessible(true);
        settings.set(stats, window);
        Rank rank = mock(Rank.class, withSettings().stubOnly());
        when(rank.getId()).thenReturn(w.rank);
        UserInfo info = mock(UserInfo.class, withSettings().stubOnly());
        when(info.getId()).thenReturn(w.user);
        when(info.getRank()).thenReturn(rank);
        List<NavigatorSavedSearch> saved = new ArrayList<>();
        for (String[] s : w.searches) saved.add(new NavigatorSavedSearch(s[1], s[2], Integer.parseInt(s[0])));
        when(info.getSavedSearches()).thenReturn(saved);
        User user = mock(User.class, withSettings().stubOnly());
        when(user.getUserInfo()).thenReturn(info);
        when(user.getUserStats()).thenReturn(stats);
        when(user.hasPermission("acc_enteranyroom")).thenReturn(w.entersAny);
        when(user.hasPermission("acc_anyroomowner")).thenReturn(w.ownsAny);

        List<String> told = new ArrayList<>();
        GameClient client = mock(GameClient.class, withSettings().stubOnly());
        when(client.getUser()).thenReturn(user);
        doAnswer(call -> {
                    ByteBuf frame = ((MessageComposer) call.getArgument(0)).compose().get();
                    told.add(ByteBufUtil.hexDump(frame));
                    return null;
                })
                .when(client)
                .sendResponse(any(MessageComposer.class));

        ConfigurationManager config = mock(ConfigurationManager.class, withSettings().stubOnly());
        when(config.getInt("hotel.navigator.popular.amount")).thenReturn(w.popular);
        when(config.getInt("hotel.navigator.popular.listtype")).thenReturn(w.listType);
        when(config.getInt("hotel.navigator.popular.category.maxresults")).thenReturn(w.perCategory);
        NavigatorManager.MAXIMUM_RESULTS_PER_PAGE = w.results;
        List<EventCategory> events = new ArrayList<>();
        for (String event : w.events.split(";")) {
            try {
                events.add(new EventCategory(event));
            } catch (Exception wrong) {
                // Left out, as when the settings are read.
            }
        }
        NewNavigatorEventCategoriesComposer.CATEGORIES = events;

        // What the database would find: the same rules by the emulator's own `matches`.
        String[] typed = {""};
        boolean seesAll = w.entersAny || w.ownsAny;
        when(rooms.searchRooms(any())).thenAnswer(call -> {
            NavigatorTextSearch.Statement statement = call.getArgument(0);
            NavigatorTextSearch.Query query = NavigatorTextSearch.parse(typed[0]);
            List<Object> values = statement.parameters();
            int limit = (Integer) values.getLast();
            int category = -1;
            if (statement.sql().contains("rooms.category = ?")) {
                category = (Integer) values.get(query.field() == NavigatorTextSearch.Field.ANYTHING ? 3 : 1);
            }
            List<R> found = new ArrayList<>();
            Map<R, Boolean> owned = new HashMap<>();
            for (R r : w.rooms) {
                NavigatorTextSearch.RoomText text = new NavigatorTextSearch.RoomText(
                        r.ownerName, r.name, r.tags, r.groupName, r.description,
                        r.eventTitle == null ? "" : r.eventTitle + " " + r.eventText);
                if (!NavigatorTextSearch.matches(query, text)) continue;
                if (!seesAll && r.state.equals("invisible")) continue;
                if (category >= 0 && r.category != category) continue;
                found.add(r);
                owned.put(r, NavigatorTextSearch.isOwner(query, text));
            }
            found.sort(Comparator.comparing((R r) -> !owned.get(r))
                    .thenComparing(r -> -r.people)
                    .thenComparing(r -> r.id));
            List<Room> result = new ArrayList<>();
            for (R r : found.subList(0, Math.min(limit, found.size()))) result.add(r.room);
            return result;
        });

        try (MockedStatic<Emulator> emulator = mockStatic(Emulator.class)) {
            emulator.when(Emulator::getGameEnvironment).thenReturn(environment);
            emulator.when(Emulator::getConfig).thenReturn(config);
            emulator.when(Emulator::getIntUnixTimestamp).thenReturn(NOW);

            NavigatorManager navigator = new NavigatorManager();
            when(environment.getNavigatorManager()).thenReturn(navigator);
            Field lifted = NavigatorManager.class.getDeclaredField("liftedRooms");
            lifted.setAccessible(true);
            List<NavigatorLiftedRoom> up = new ArrayList<>();
            for (int[] l : w.lifted) up.add(new NavigatorLiftedRoom(l[0], l[1], "teaser.png", "Up " + l[0]));
            lifted.set(navigator, up);

            ask("data", new RequestNewNavigatorDataEvent(), client, told, "");
            ask("categories", new RequestRoomCategoriesEvent(), client, told, "");

            String[] views = {
                "official_view", "hotel_view", "roomads_view", "myworld_view", "favorites", "my", "history_freq",
                "my_groups", "with_rights", "official-root", "popular", "categories", "with_friends", "highest_score",
                "query", "groups", "Category 2", "CAPTION_3", "caption_bc", "nothing", ""
            };
            List<String[]> asked = new ArrayList<>();
            for (String view : views) asked.add(new String[] {view, ""});
            String[] prefixes = {"", "owner:", "RoomName:", "tag: ", "group:", "desc:", "promo:", "other:", " "};
            for (int i = 0; i < 26; i++) {
                asked.add(new String[] {pick(views), pick(prefixes) + (random.nextInt(9) == 0 ? "" : pick(WORDS))});
            }
            asked.add(new String[] {"hotel_view", "lab"});
            asked.add(new String[] {"query", "lab"});
            asked.add(new String[] {"hotel_view", "l".repeat(70)});
            asked.add(new String[] {"v".repeat(129), "lab"});
            for (String[] a : asked) {
                // The emulator takes hidden rooms out of its own lists for good, for whoever may not see them.
                navigator.publicCategories.clear();
                for (P p : w.publics) {
                    ResultSet row = mock(ResultSet.class);
                    when(row.getInt("id")).thenReturn(p.id);
                    when(row.getString("name")).thenReturn(p.name);
                    when(row.getString("image")).thenReturn(p.thumbnails ? "1" : "0");
                    when(row.getInt("order_num")).thenReturn(p.order);
                    NavigatorPublicCategory category = new NavigatorPublicCategory(row);
                    for (Room room : of(w, p.rooms)) category.addRoom(room);
                    navigator.publicCategories.put(p.id, category);
                }
                typed[0] = a[1].length() > 64 ? a[1].substring(0, 64) : a[1];
                ask("rooms", new RequestNewNavigatorRoomsEvent(), client, told, gson.toJson(a), a[0], a[1]);
            }
        }
    }
}
