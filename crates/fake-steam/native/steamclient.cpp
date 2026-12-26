// A Steam client that knows what a file tells it, for the tests to load in place of the real one.
//
// It is a real C++ library behind the same three exports, so what the tests hold Samrr to is
// what a compiler makes of the interfaces: the order of the virtual tables, the way a method
// returns an account, and the packing of a callback.
//
// FAKE_STEAM_STATE names the file. Each line is one fact, its fields set apart by tabs:
//
//   start        <name>                             which start of the client this is
//   option       <name>
//   app          <app>                                  an app the account owns
//   data         <app> <key> <value>
//   achievement  <app> <name> <0 or 1> <unlock time>
//   int          <app> <name> <value>
//   float        <app> <name> <value>
//   percent      <app> <name> <how many of a hundred players have it>
//
// What is stored is written back to it, so that the next program to load the client finds it.
#include "interfaces.h"

#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <filesystem>
#include <fstream>
#include <map>
#include <set>
#include <sstream>
#include <string>
#include <system_error>
#include <thread>
#include <utility>
#include <vector>

#if defined(_WIN32)
#define EXPORT extern "C" __declspec(dllexport)
#else
#define EXPORT extern "C" __attribute__((visibility("default")))
#endif

namespace {

constexpr HSteamPipe kPipe = 7;
constexpr HSteamUser kUser = 3;
constexpr uint64_t kAccount = 76561197960287930ULL;
constexpr uint32_t kStoreTime = 1735100000;

constexpr int kOk = 1;
constexpr int kFail = 2;
constexpr int kNoConnection = 3;
constexpr int kInvalidParam = 8;

// The kind of a callback that Samrr does not wait for.
constexpr int kSomethingElse = 7;

// How long a client that is slow takes to answer.
constexpr std::chrono::milliseconds kSlow{400};

struct Achievement {
    bool achieved = false;
    uint32_t time = 0;
};

// The achievements and statistics of one app, by name.
struct Stats {
    std::map<std::string, Achievement> achievements;
    std::map<std::string, int32_t> integers;
    std::map<std::string, float> floats;

    // How many of a hundred players have each achievement.
    std::map<std::string, float> percentages;
};

struct State {
    // Which start of the client this is. Whoever talks to an earlier one gets no answer.
    std::string start;
    std::set<std::string> options;
    std::set<uint32_t> owned;
    std::map<std::pair<uint32_t, std::string>, std::string> data;
    std::map<uint32_t, Stats> stats;
};

State g_state;
Stats g_current;
bool g_received = false;

// The request for the percentages of all players, and whether its answer came.
constexpr SteamAPICall kPercentagesCall = 77;
bool g_has_percentages = false;

// Something the client says, and when it did.
struct Callback {
    int kind;
    std::vector<uint8_t> bytes;
    std::chrono::steady_clock::time_point told = std::chrono::steady_clock::now();
};

std::deque<Callback> g_callbacks;

// What whoever talks to the client holds on to. A real one takes a program that does not let go
// of these for one that still runs.
bool g_has_pipe = false;
bool g_has_user = false;
bool g_callback_taken = false;

bool has(const char* option) { return g_state.options.count(option) > 0; }

const char* state_path() {
    const char* path = std::getenv("FAKE_STEAM_STATE");
    return path == nullptr ? "" : path;
}

// Whether a test holds back every answer, for which it puts a file beside the state. It lets go of
// them by taking the file away, so nothing depends on how fast either of the two is. The file is not
// opened to see whether it is there, as Windows takes no file away that somebody has open.
bool is_held() {
    std::error_code unknown;
    return std::filesystem::exists(std::string(state_path()) + ".hold", unknown);
}

// Whether something was changed and not stored, which a file beside the state tells the tests. A
// real client stores it once the program that changed it ends.
void set_pending(bool pending) {
    const std::string path = std::string(state_path()) + ".pending";

    if (pending) {
        std::ofstream(path) << "pending";
    } else {
        std::remove(path.c_str());
    }
}

// Answer nobody who talks to this start of the client any more, as when it is closed.
void leave() { g_state.start = "gone"; }

uint32_t running_app() {
    // A program that Steam started itself is told by this one, which it may hand down.
    const char* game = std::getenv("SteamGameId");
    const char* app = game != nullptr ? game : std::getenv("SteamAppId");
    return app == nullptr ? 0 : static_cast<uint32_t>(std::strtoul(app, nullptr, 10));
}

State read_state() {
    State state;
    std::ifstream file(state_path());
    std::string line;

    while (std::getline(file, line)) {
        if (!line.empty() && line.back() == '\r') {
            line.pop_back();
        }

        std::vector<std::string> fields;
        std::stringstream stream(line);
        std::string field;
        while (std::getline(stream, field, '\t')) {
            fields.push_back(field);
        }

        if (fields.size() < 2) {
            continue;
        }

        const std::string& kind = fields[0];
        if (kind == "start") {
            state.start = fields[1];
            continue;
        }
        if (kind == "option") {
            state.options.insert(fields[1]);
            continue;
        }

        const uint32_t app = static_cast<uint32_t>(std::strtoul(fields[1].c_str(), nullptr, 10));
        if (kind == "app") {
            state.owned.insert(app);
        } else if (kind == "data" && fields.size() == 4) {
            state.data[{app, fields[2]}] = fields[3];
        } else if (kind == "achievement" && fields.size() == 5) {
            state.stats[app].achievements[fields[2]] = Achievement{
                fields[3] == "1",
                static_cast<uint32_t>(std::strtoul(fields[4].c_str(), nullptr, 10)),
            };
        } else if (kind == "int" && fields.size() == 4) {
            state.stats[app].integers[fields[2]] =
                static_cast<int32_t>(std::strtol(fields[3].c_str(), nullptr, 10));
        } else if (kind == "float" && fields.size() == 4) {
            state.stats[app].floats[fields[2]] = std::strtof(fields[3].c_str(), nullptr);
        } else if (kind == "percent" && fields.size() == 4) {
            state.stats[app].percentages[fields[2]] = std::strtof(fields[3].c_str(), nullptr);
        }
    }

    return state;
}

void save_state() {
    std::ofstream file(state_path(), std::ios::trunc | std::ios::binary);
    file.precision(9);

    if (!g_state.start.empty()) {
        file << "start\t" << g_state.start << "\n";
    }
    for (const auto& option : g_state.options) {
        file << "option\t" << option << "\n";
    }
    for (const auto app : g_state.owned) {
        file << "app\t" << app << "\n";
    }
    for (const auto& [key, value] : g_state.data) {
        file << "data\t" << key.first << "\t" << key.second << "\t" << value << "\n";
    }
    for (const auto& [app, stats] : g_state.stats) {
        for (const auto& [name, achievement] : stats.achievements) {
            file << "achievement\t" << app << "\t" << name << "\t" << achievement.achieved << "\t"
                 << achievement.time << "\n";
        }
        for (const auto& [name, value] : stats.integers) {
            file << "int\t" << app << "\t" << name << "\t" << value << "\n";
        }
        for (const auto& [name, value] : stats.floats) {
            file << "float\t" << app << "\t" << name << "\t" << value << "\n";
        }
        for (const auto& [name, value] : stats.percentages) {
            file << "percent\t" << app << "\t" << name << "\t" << value << "\n";
        }
    }
}

// The number of a game as a callback gives it, which has room for 24 bits of that of its app.
uint64_t game_id(uint32_t app) { return app & 0xFFFFFFu; }

template <typename T>
void tell(const T& callback) {
    std::vector<uint8_t> bytes(sizeof(T));
    std::memcpy(bytes.data(), &callback, sizeof(T));
    g_callbacks.push_back(Callback{T::kKind, std::move(bytes)});
}

// Say something that breaks off half way, as nothing promises that it does not.
template <typename T>
void tell_half(const T& callback) {
    tell(callback);
    g_callbacks.back().bytes.resize(sizeof(T) / 2);
}

class User final : public IUser {
public:
    HSteamUser GetHSteamUser() override { return kUser; }
    bool BLoggedOn() override { return !has("offline"); }
    SteamId GetSteamID() override {
        // Whoever signs in next is somebody else.
        return SteamId{account_ + (has("other-account") ? 2 : 0)};
    }

private:
    // Kept in the object, so that it matters which one is asked.
    uint64_t account_ = kAccount;
} g_user;

class UserStats final : public IUserStats {
public:
    bool GetStat(const char* name, int32_t* value) override {
        return read(g_current.integers, name, value);
    }

    bool GetStat(const char* name, float* value) override {
        return read(g_current.floats, name, value);
    }

    bool SetStat(const char* name, int32_t value) override {
        return write(g_current.integers, name, value);
    }

    bool SetStat(const char* name, float value) override {
        return write(g_current.floats, name, value);
    }

    bool UpdateAvgRateStat(const char*, float, double) override { return false; }

    bool GetAchievement(const char* name, bool* achieved) override {
        uint32_t time = 0;
        return GetAchievementAndUnlockTime(name, achieved, &time);
    }

    bool SetAchievement(const char* name) override { return change(name, true); }
    bool ClearAchievement(const char* name) override { return change(name, false); }

    bool GetAchievementAndUnlockTime(const char* name, bool* achieved, uint32_t* time) override {
        Achievement achievement;
        if (!read(g_current.achievements, name, &achievement)) {
            return false;
        }

        *achieved = achievement.achieved;
        *time = achievement.time;
        return true;
    }

    bool StoreStats() override {
        if (!g_received || has("refuse-store")) {
            return false;
        }

        const uint32_t app = running_app();
        const bool rejected = has("reject-store");

        // Values that go against the limits are taken back, and everything else is stored.
        if (rejected) {
            g_current.integers = g_state.stats[app].integers;
            g_current.floats = g_state.stats[app].floats;
        }
        if (!has("fail-store")) {
            g_state.stats[app] = g_current;
            save_state();
            set_pending(false);
        }

        if (!has("silent")) {
            const int result = rejected ? kInvalidParam : has("fail-store") ? kFail : kOk;

            tell_half(StatsStored{game_id(app), result});
            tell(StatsStored{game_id(app), result});
        }
        if (has("leave-after-store")) {
            leave();
        }
        if (has("take-away-after-store")) {
            g_state.owned.erase(app);
        }
        return true;
    }

    int GetAchievementIcon(const char*) override { return 0; }

    const char* GetAchievementDisplayAttribute(const char*, const char*) override { return ""; }

    bool IndicateAchievementProgress(const char*, uint32_t, uint32_t) override { return false; }

    uint32_t GetNumAchievements() override {
        return static_cast<uint32_t>(g_current.achievements.size());
    }

    const char* GetAchievementName(uint32_t) override { return ""; }

    SteamAPICall RequestUserStats(SteamId user) override {
        const SteamId account = SteamId{kAccount + (has("other-account") ? 2 : 0)};
        if (user.all() != account.all() || has("deaf") || read_state().start != g_state.start) {
            return 0;
        }
        if (has("silent")) {
            return 1;
        }

        const uint32_t app = running_app();
        const bool owned = g_state.owned.count(app) > 0 && !has("no-stats");

        if (owned) {
            g_current = g_state.stats[app];
            g_received = true;
            set_pending(false);
        }

        // Another game's word comes first, which is not to be taken for this one's, after
        // something else that says nothing.
        g_callbacks.push_back(Callback{kSomethingElse, {}});
        tell_half(StatsReceived{game_id(app), kFail, account});
        tell(StatsReceived{game_id(app + 1), kFail, account});
        tell(StatsReceived{game_id(app),
                           has("no-connection") ? kNoConnection : owned ? kOk : kFail,
                           account});
        // The same game is asked about for friends, whose answers are not the player's.
        tell(StatsReceived{game_id(app), kInvalidParam, SteamId{kAccount + 1}});
        return 1;
    }

    bool GetUserStat(SteamId, const char*, int32_t*) override { return false; }
    bool GetUserStat(SteamId, const char*, float*) override { return false; }
    bool GetUserAchievement(SteamId, const char*, bool*) override { return false; }

    bool GetUserAchievementAndUnlockTime(SteamId, const char*, bool*, uint32_t*) override {
        return false;
    }

    bool ResetAllStats(bool achievements_too) override {
        if (!g_received) {
            return false;
        }

        for (auto& [name, value] : g_current.integers) {
            value = 0;
        }
        for (auto& [name, value] : g_current.floats) {
            value = 0.0f;
        }
        if (achievements_too) {
            for (auto& [name, achievement] : g_current.achievements) {
                achievement = Achievement{};
            }
        }
        set_pending(true);
        return StoreStats();
    }

    SteamAPICall FindOrCreateLeaderboard(const char*, int, int) override { return 0; }
    SteamAPICall FindLeaderboard(const char*) override { return 0; }
    const char* GetLeaderboardName(uint64_t) override { return ""; }
    int GetLeaderboardEntryCount(uint64_t) override { return 0; }
    int GetLeaderboardSortMethod(uint64_t) override { return 0; }
    int GetLeaderboardDisplayType(uint64_t) override { return 0; }
    SteamAPICall DownloadLeaderboardEntries(uint64_t, int, int, int) override { return 0; }

    SteamAPICall DownloadLeaderboardEntriesForUsers(uint64_t, SteamId*, int) override { return 0; }

    bool GetDownloadedLeaderboardEntry(uint64_t, int, void*, int32_t*, int) override {
        return false;
    }

    SteamAPICall UploadLeaderboardScore(uint64_t, int, int32_t, const int32_t*, int) override {
        return 0;
    }

    SteamAPICall AttachLeaderboardUGC(uint64_t, uint64_t) override { return 0; }
    SteamAPICall GetNumberOfCurrentPlayers() override { return 0; }

    // Without an answer, what is asked for next is as unknown as before.
    SteamAPICall RequestGlobalAchievementPercentages() override {
        if (has("no-percentages")) {
            return 0;
        }
        if (has("ends-at-percentages")) {
            std::_Exit(1);
        }
        // Another request is done before this one is.
        tell_half(CallCompleted{kPercentagesCall, 1110, 12});
        tell(CallCompleted{kPercentagesCall + 1, 1110, 12});
        if (!has("silent-percentages")) {
            tell(CallCompleted{kPercentagesCall, 1110, 12});
        }
        return kPercentagesCall;
    }

    int GetMostAchievedAchievementInfo(char*, uint32_t, float*, bool*) override { return -1; }

    int GetNextMostAchievedAchievementInfo(int, char*, uint32_t, float*, bool*) override {
        return -1;
    }

    bool GetAchievementAchievedPercent(const char* name, float* percent) override {
        return g_has_percentages && read(g_current.percentages, name, percent);
    }

private:
    template <typename T>
    static bool read(const std::map<std::string, T>& values, const char* name, T* value) {
        const auto found = values.find(name);
        if (!g_received || found == values.end()) {
            return false;
        }

        *value = found->second;
        return true;
    }

    template <typename T>
    static bool write(std::map<std::string, T>& values, const char* name, T value) {
        const auto found = values.find(name);
        if (!g_received || found == values.end()) {
            if (has("leave-when-refused")) {
                leave();
            }
            return false;
        }

        found->second = value;
        set_pending(true);
        return true;
    }

    static bool change(const char* name, bool achieved) {
        const uint32_t time = achieved ? kStoreTime : 0;
        return write(g_current.achievements, name, Achievement{achieved, time});
    }
} g_user_stats;

class AppData final : public IAppData {
public:
    int GetAppData(uint32_t app, const char* key, char* value, int length) override {
        const auto found = g_state.data.find({app, key});
        if (found == g_state.data.end() || length <= 0) {
            // Nothing promises that the buffer is left alone.
            if (length > 1) {
                std::snprintf(value, static_cast<size_t>(length), "?");
            }
            return 0;
        }

        std::snprintf(value, static_cast<size_t>(length), "%s", found->second.c_str());
        return static_cast<int>(found->second.size()) + 1;
    }
} g_app_data;

class Apps final : public IApps {
public:
    bool BIsSubscribed() override { return true; }
    bool BIsLowViolence() override { return false; }
    bool BIsCybercafe() override { return false; }
    bool BIsVACBanned() override { return false; }
    const char* GetCurrentGameLanguage() override {
        return has("no-language") ? nullptr : has("french") ? "french" : "english";
    }
    const char* GetAvailableGameLanguages() override { return "english,french"; }
    bool BIsSubscribedApp(uint32_t app) override { return g_state.owned.count(app) > 0; }
} g_apps;

class Utils final : public IUtils {
public:
    uint32_t GetSecondsSinceAppActive() override { return 0; }
    uint32_t GetSecondsSinceComputerActive() override { return 0; }
    int GetConnectedUniverse() override { return 1; }
    uint32_t GetServerRealTime() override { return kStoreTime; }
    const char* GetIPCountry() override { return "MA"; }
    bool GetImageSize(int, uint32_t*, uint32_t*) override { return false; }
    bool GetImageRGBA(int, uint8_t*, int) override { return false; }
    bool GetCSERIPPort(uint32_t*, uint16_t*) override { return false; }
    uint8_t GetCurrentBatteryPower() override { return 255; }
    uint32_t GetAppID() override { return has("wrong-app") ? 1 : running_app(); }
} g_utils;

class Client final : public IClient {
public:
    HSteamPipe CreateSteamPipe() override {
        g_state = read_state();
        if (has("noisy")) {
            // The real client prints to whatever loads it, and does not always end the line.
            std::printf("Setting breakpad minidump AppID = %u\nCAppInfoCache", running_app());
            std::fflush(stdout);
        }
        while (has("frozen")) {
            std::this_thread::sleep_for(std::chrono::seconds(1));
        }
        if (has("no-pipe") || g_has_pipe) {
            return 0;
        }
        g_has_pipe = true;
        // A trace for the tests that somebody was here, however short.
        std::ofstream(std::string(state_path()) + ".met") << "met";
        return kPipe;
    }

    bool BReleaseSteamPipe(HSteamPipe pipe) override {
        // It is still in use for as long as the user is.
        g_has_pipe = g_has_pipe && (pipe != kPipe || g_has_user);
        return !g_has_pipe;
    }

    HSteamUser ConnectToGlobalUser(HSteamPipe pipe) override {
        g_has_user = pipe == kPipe && !has("no-user");
        return g_has_user ? kUser : 0;
    }

    HSteamUser CreateLocalUser(HSteamPipe*, int) override { return 0; }
    void ReleaseUser(HSteamPipe pipe, HSteamUser user) override {
        // Letting go of a user there never was leaves the client in a state of its own.
        g_has_user = pipe != kPipe || user != kUser;
    }

    IUser* GetISteamUser(HSteamUser user, HSteamPipe pipe, const char* version) override {
        return knows(user, pipe, version, "SteamUser012") ? &g_user : nullptr;
    }

    void* GetISteamGameServer(HSteamUser, HSteamPipe, const char*) override { return nullptr; }
    void SetLocalIPBinding(uint32_t, uint16_t) override {}
    void* GetISteamFriends(HSteamUser, HSteamPipe, const char*) override { return nullptr; }

    IUtils* GetISteamUtils(HSteamPipe pipe, const char* version) override {
        const bool known = knows(kUser, pipe, version, "SteamUtils005");
        return known && !has("no-utils") ? &g_utils : nullptr;
    }

    void* GetISteamMatchmaking(HSteamUser, HSteamPipe, const char*) override { return nullptr; }

    void* GetISteamMatchmakingServers(HSteamUser, HSteamPipe, const char*) override {
        return nullptr;
    }

    void* GetISteamGenericInterface(HSteamUser, HSteamPipe, const char*) override {
        return nullptr;
    }

    IUserStats* GetISteamUserStats(
        HSteamUser user, HSteamPipe pipe, const char* version) override {
        const bool known = knows(user, pipe, version, "STEAMUSERSTATS_INTERFACE_VERSION013");
        return known && !has("old-client") ? &g_user_stats : nullptr;
    }

    void* GetISteamGameServerStats(HSteamUser, HSteamPipe, const char*) override {
        return nullptr;
    }

    void* GetISteamApps(HSteamUser user, HSteamPipe pipe, const char* version) override {
        if (knows(user, pipe, version, "STEAMAPPS_INTERFACE_VERSION001")) {
            return static_cast<IAppData*>(&g_app_data);
        }
        if (knows(user, pipe, version, "STEAMAPPS_INTERFACE_VERSION008")) {
            return static_cast<IApps*>(&g_apps);
        }
        return nullptr;
    }

private:
    static bool knows(
        HSteamUser user, HSteamPipe pipe, const char* asked, const char* version) {
        return user == kUser && pipe == kPipe && std::strcmp(asked, version) == 0;
    }
} g_client;

}  // namespace

EXPORT void* CreateInterface(const char* version, int* result) {
    g_state = read_state();
    const bool known = std::strcmp(version, "SteamClient018") == 0 && !has("no-client");
    if (result != nullptr) {
        *result = known ? 0 : 1;
    }
    return known ? static_cast<IClient*>(&g_client) : nullptr;
}

// Like the real client, it gives nothing more until what it gave last is let go of.
EXPORT bool Steam_BGetCallback(HSteamPipe pipe, CallbackMessage* message, SteamAPICall*) {
    while (has("frozen-later")) {
        std::this_thread::sleep_for(std::chrono::seconds(1));
    }
    if (pipe != kPipe || g_callbacks.empty() || g_callback_taken) {
        return false;
    }
    if (has("slow") && std::chrono::steady_clock::now() - g_callbacks.front().told < kSlow) {
        return false;
    }
    if (is_held()) {
        return false;
    }

    auto& [kind, bytes, told] = g_callbacks.front();
    // One that says nothing may still claim a length.
    *message = bytes.empty()
                   ? CallbackMessage{kUser, kind, nullptr, 4}
                   : CallbackMessage{kUser, kind, bytes.data(), static_cast<int>(bytes.size())};
    g_callback_taken = true;
    return true;
}

EXPORT void Steam_FreeLastCallback(HSteamPipe pipe) {
    if (pipe == kPipe && g_callback_taken) {
        // What it was asked for is there once it said so, and not before.
        const Callback& callback = g_callbacks.front();
        if (callback.kind == CallCompleted::kKind &&
            callback.bytes.size() == sizeof(CallCompleted)) {
            CallCompleted completed{};
            std::memcpy(&completed, callback.bytes.data(), sizeof(completed));
            g_has_percentages |= completed.call == kPercentagesCall;
        }

        g_callbacks.pop_front();
        g_callback_taken = false;
    }
}
