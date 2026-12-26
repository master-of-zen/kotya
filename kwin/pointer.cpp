// SPDX-License-Identifier: GPL-3.0-or-later
#include <effect/effecthandler.h>
#include <cursor.h>
#include <cursorsource.h>
#include <input.h>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusServiceWatcher>
#include <QQmlExtensionPlugin>
#include <qqml.h>
#include <QTimer>

// The desktop app owns all rendering and animation. This object never grabs
// input. Only pointer movement, button, wheel and cursor state reach the app.
class PointerBridge : public QObject
{
    Q_OBJECT
    QDBusConnection bus = QDBusConnection::sessionBus();
    const QString interface = QStringLiteral("org.kotya.Cursor");
    const QString receiver = interface;
    QDBusServiceWatcher owner;
    QTimer lease, motion;
    bool enabled = false, replace = false, hidden = false, locking = false;
    int buttons = 0, wheel = 0;
    QPointF pos;

    bool allowed() const {
        return KWin::effects && !locking && !KWin::effects->isScreenLocked()
               && !KWin::effects->hasActiveFullScreenEffect();
    }
    void setHidden(bool hide) {
        if (hidden == hide || !KWin::effects)
            return;
        hidden = hide;
        if (hide)
            KWin::effects->hideCursor();
        else
            KWin::effects->showCursor();
    }
    bool busy() const {
        auto *source = KWin::Cursors::self()->mouse()->source();
        auto *shape = qobject_cast<KWin::ShapeCursorSource *>(source);
        return shape && (shape->shape() == "wait" || shape->shape() == "progress"
                         || shape->shape() == "watch" || shape->shape() == "left_ptr_watch");
    }
    void send() {
        motion.stop();
        if (!enabled)
            return;
        const bool active = allowed();
        auto msg = QDBusMessage::createMethodCall(receiver, "/Pointer", interface, "Update");
        msg << (active ? pos.x() : 0.0) << (active ? pos.y() : 0.0)
            << (active ? buttons : 0) << active << hidden
            << (active ? wheel : 0) << (active && busy());
        wheel = 0;
        msg.setAutoStartService(false);
        bus.send(msg);
    }
    void refresh() {
        setHidden(enabled && replace && allowed());
        if (enabled && allowed()) {
            pos = KWin::effects->cursorPos();
            buttons = KWin::input()->qtButtonStates().toInt() & 7;
        }
        send();
    }
    void stop() {
        lease.stop();
        motion.stop();
        enabled = replace = false;
        buttons = wheel = 0;
        setHidden(false);
    }
private Q_SLOTS:
    void status(bool running, bool useCat) {
        if (!running) {
            stop();
            return;
        }
        lease.start();
        enabled = true;
        replace = useCat;
        refresh();
    }
public:
    PointerBridge() {
        owner.setConnection(bus);
        owner.setWatchMode(QDBusServiceWatcher::WatchForUnregistration);
        owner.addWatchedService(receiver);
        auto *effects = KWin::effects;
        if (!effects)
            return;
        lease.setInterval(1600);
        lease.setSingleShot(true);
        motion.setInterval(5);
        motion.setSingleShot(true);
        motion.setTimerType(Qt::PreciseTimer);
        connect(&lease, &QTimer::timeout, this, &PointerBridge::stop);
        connect(&motion, &QTimer::timeout, this, &PointerBridge::send);
        connect(&owner, &QDBusServiceWatcher::serviceUnregistered, this, [this] {
            stop();
            bus.disconnect(receiver, "/Pointer", interface, "Status", this, SLOT(status(bool,bool)));
        });
        connect(effects, &KWin::EffectsHandler::screenAboutToLock, this, [this] {
            locking = true;
            buttons = 0;
            refresh();
        });
        connect(effects, &KWin::EffectsHandler::screenLockingChanged, this, [this](bool locked) {
            locking = locked;
            refresh();
        });
        connect(effects, &KWin::EffectsHandler::hasActiveFullScreenEffectChanged,
                this, &PointerBridge::refresh);
        connect(effects, &KWin::EffectsHandler::mouseChanged, this,
                [this](QPointF point, QPointF, Qt::MouseButtons current) {
            if (!enabled || !allowed())
                return;
            const int next = current.toInt() & 7;
            if (point == pos && buttons == next)
                return;
            pos = point;
            if (buttons != next) {
                buttons = next;
                send();
            } else if (!motion.isActive()) {
                motion.start();
            }
        });
        connect(effects, &KWin::EffectsHandler::cursorShapeChanged, this, &PointerBridge::send);
        connect(KWin::input(), &KWin::InputRedirection::pointerAxisChanged, this,
                [this](KWin::PointerAxis, qreal delta) {
            if (enabled && allowed() && delta != 0) {
                wheel = delta > 0 ? 1 : -1;
                send();
            }
        });
        bus.connect(receiver, "/Pointer", interface, "Status", this, SLOT(status(bool,bool)));
    }
    ~PointerBridge() override { stop(); }
};

class KotyaPlugin final : public QQmlExtensionPlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QQmlExtensionInterface_iid)
public:
    void registerTypes(const char *uri) override {
        qmlRegisterType<PointerBridge>(uri, 1, 0, "PointerBridge");
    }
};
#include "pointer.moc"
